package org.homefellow.app.core

import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import uniffi.homefellow_ffi.Handle
import uniffi.homefellow_ffi.Keychain
import uniffi.homefellow_ffi.Transport
import uniffi.homefellow_ffi.command
import uniffi.homefellow_ffi.isRead
import uniffi.homefellow_ffi.isTransfer
import uniffi.homefellow_ffi.openWithKeychain

/** A command the core refused: its code (harness/README.md lists them) and its words for people. */
class CoreRefusal(val code: String, message: String, val detail: Any?) : Exception(message)

/** Only the typed delivery layer and the debug and instrumentation harnesses see raw replies. */
@RequiresOptIn("Use a request with its reply decoder.")
@Retention(AnnotationRetention.BINARY)
@Target(AnnotationTarget.FUNCTION)
internal annotation class RawCoreTransport

/**
 * The open household in Rust. One JSON command at a time on its own thread for changes and keeping in step, and
 * reads on a second thread, so a read never waits behind a sync waiting on the network. Never the main thread.
 */
class Core private constructor(private val session: CoreSession<Handle>, internal val accessRevision: String?) : AutoCloseable {
    constructor(folder: File, keychain: Keychain, transport: Transport, httpsOnly: Boolean) :
        this(CoreSession.open {
            check(folder.isDirectory || folder.mkdirs()) { "Cannot open local storage" }
            openWithKeychain(folder.path, keychain, transport, httpsOnly)
        }, null)

    /** Share the same handle and queues. Rust checks the initiating presentation before dispatch. */
    internal fun at(revision: String?): Core = if (revision == accessRevision) this else Core(session, revision)

    /** Only the process owner or the creator of an isolated copy closes the shared session. */
    override fun close() = session.close()

    private fun dispatch(handle: Handle, json: JSONObject): JSONObject {
        Enrollment.current.check(json)
        return JSONObject(command(handle, json.toString()))
    }

    /** Runs one command and returns its whole reply, whether or not it was refused. */
    @RawCoreTransport
    internal suspend fun run(json: JSONObject): JSONObject {
        val name = json.optString("do")
        return session.run(isRead(name), isTransfer(name)) { handle ->
            dispatch(handle, json)
        }
    }

    /**
     * Runs `name` with `fields` and returns the reply, or throws its refusal. A save gets a fresh id unless a
     * draft supplies the same token on every attempt.
     */
    @RawCoreTransport
    internal suspend fun call(
        name: CoreOperation, fields: Map<String, Any?> = emptyMap(), saves: Boolean = false, token: String? = null,
        committed: suspend () -> Unit = {},
    ): JSONObject {
        val (reply, valid) = session.run(isRead(name.wire), isTransfer(name.wire)) { handle ->
            val json = CoreWire.command(name, fields, saves, token, accessRevision)
            val shape = WireModels.shape(name)
            shape.requireRequest(json)
            val value = CoreWire.checked(dispatch(handle, json))
            value to shape.acceptsSuccess(value)
        }
        // The caller refreshes on a committed effect even when the refreshed
        // record is the only way to recover an unreadable receipt.
        committed()
        if (!valid) unreadable(name.wire)
        return reply
    }

    companion object {
        /** A Kotlin value as JSON: maps and lists become objects and arrays, null becomes JSON's null. */
        fun wrap(v: Any?): Any = when (v) {
            null -> JSONObject.NULL
            is Map<*, *> -> JSONObject().also { o ->
                v.forEach { (k, x) ->
                    if (k !is String) throw CoreRefusal(RefusalCode.BadArgument.wire, "Invalid field name", null)
                    o.put(k, wrap(x))
                }
            }
            is List<*> -> JSONArray().also { a -> v.forEach { a.put(wrap(it)) } }
            else -> v
        }
    }
}

package org.homefellow.app

import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.countField
import org.homefellow.app.core.flagField
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.rows
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.homefellow.app.settings.NearCheckInfo
import org.json.JSONObject

/** The nearby transport carries opaque values. Only the Rust device can admit
 * someone, identify a refill or accept the arriving copy and photos. */
internal object NearRequests {
    class Limits(val copyBytes: Long, val fileBytes: Long)
    class Transfer(val path: String, val length: Long, val sha256: String)
    class Admission(val copy: Transfer, val invite: String?)
    class Photos(val files: List<Transfer>, val notHeld: List<String>)

    fun hello(name: String, secret: String) = CoreEffect(
        CoreOperation.NearHello, mapOf("name" to name, "secret" to secret),
    ) { it.textField("hello") }

    val limits = CoreRead(CoreOperation.CopyLimits, emptyMap()) {
        Limits(it.countField("copy_bytes"), it.countField("file_bytes"))
    }

    fun check(hello: String, secret: String) = CoreRead(
        CoreOperation.NearCheck, mapOf("hello" to hello, "secret" to secret),
    ) {
        NearCheckInfo(
            device = it.textField("device"),
            name = it.optionalText("name") ?: "New phone",
            belongs = it.flagField("belongs"),
            confirmation = it.textField("confirmation"),
            nonce = it.textField("nonce"),
        )
    }

    fun confirmation(hello: String, secret: String, nonce: String) = CoreRead(
        CoreOperation.NearConfirmation, mapOf("hello" to hello, "secret" to secret, "nonce" to nonce),
    ) { it.textField("confirmation") }

    private fun transfer(reply: JSONObject) = Transfer(
        reply.textField("path"), reply.countField("length"), reply.textField("sha256"),
    )

    fun admit(hello: String, secret: String, adult: Boolean, path: String) = CoreEffect(
        CoreOperation.AdmitNear, mapOf("hello" to hello, "secret" to secret, "adult" to adult, "path" to path),
    ) {
        val copy = transfer(it)
        if (copy.path != path || copy.length == 0L || !it.has("invite_sealed")) unreadable("copy")
        Admission(copy, if (it.isNull("invite_sealed")) null else it.textField("invite_sealed"))
    }

    val cancel = CoreEffect(CoreOperation.CancelNear, emptyMap()) {
        if (!it.flagField("cancelled")) unreadable("cancelled")
    }

    fun joined(device: String) = CoreEffect(CoreOperation.NearJoined, mapOf("device" to device)) {
        it.flagField("joined")
    }

    val amMember = CoreRead(CoreOperation.NearAmIIn, emptyMap()) { it.flagField("joined") }

    /** Use the original copy operation and delivery ID behavior for each path. */
    fun load(info: NearInviteInfo, path: String, deviceType: String): CoreSave<DeviceAccess> {
        val operation = if (info.inviteSealed == null) CoreOperation.LoadNear else CoreOperation.JoinNear
        val fields = buildMap<String, Any?> {
            put("path", path)
            if (info.inviteSealed != null) {
                put("invite_sealed", info.inviteSealed)
                put("device_name", info.assignedName)
                put("device_type", deviceType)
                if (info.isShared) put("shared", true)
                else if (info.assignedPerson != null) put("person", info.assignedPerson)
            }
        }
        return CoreSave(operation, fields, { reply ->
            DeviceAccess.from(reply).takeIf { it.member } ?: unreadable("state")
        })
    }

    fun owed(refill: Boolean) = CoreRead(
        if (refill) CoreOperation.MissingFiles else CoreOperation.FilesOwed, emptyMap(),
    ) { it.nearFileIds("files") }

    fun preparePhotos(ids: List<String>, directory: String): CoreEffect<Photos> {
        val asked = ids.toSet()
        return CoreEffect(CoreOperation.NearFiles, mapOf("files" to ids.toList(), "dir" to directory)) { reply ->
            val seen = mutableSetOf<String>()
            val files = reply.rows("files").map {
                val id = it.textField("file")
                if (id !in asked || !seen.add(id)) unreadable("files")
                transfer(it)
            }
            val missing = reply.nearFileIds("not_held")
            if (missing.any { it !in asked || !seen.add(it) }) unreadable("not_held")
            Photos(files, missing)
        }
    }

    fun notHeld(ids: List<String>) = CoreSave(
        CoreOperation.NearFilesNotHeld, mapOf("files" to ids.toList()), { it.countField("files_owed") },
    )

    fun takePhoto(path: String) = CoreSave(CoreOperation.TakeNearFile, mapOf("path" to path), {
        it.countField("files_owed")
        it.textField("file")
    })
}

internal fun JSONObject.nearFileIds(key: String): List<String> {
    val ids = optJSONArray(key) ?: unreadable(key)
    return List(ids.length()) { i ->
        (ids.opt(i) as? String)?.takeIf { it.isNotBlank() } ?: unreadable(key)
    }
}

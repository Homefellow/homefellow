package org.homefellow.app.ask

import android.content.Context
import java.io.File
import kotlin.coroutines.coroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import org.homefellow.app.HomeModel
import org.homefellow.app.access
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.unreadable

/** A picker and the Wi-Fi keeper can finish at the same time. Use the
 * choice each saw, and retire files only after the core accepted the switch. */
internal class AskModelActions(
    private val current: () -> Boolean,
    private val read: suspend () -> AskModelConfig?,
    private val save: suspend (CoreEffect<AskModelConfig?>) -> AskModelConfig?,
) {
    companion object {
        fun forAccess(model: HomeModel, revision: String?) = AskModelActions(
            current = { model.state.value.run { access.personal && accessRevision == revision } },
            read = { model.read(AskRequests.model) },
            save = { model.perform(it) },
        )
    }

    private suspend fun checkCurrent(matches: Boolean = true) {
        coroutineContext.ensureActive()
        if (!matches || !current()) throw CancellationException("Ask selection changed")
    }

    suspend fun update(previous: AskModelConfig?, next: AskModelConfig?): AskModelConfig? {
        checkCurrent()
        val kept = try {
            save(AskRequests.setModel(previous, next))
        } catch (failure: CoreRefusal) {
            if (failure.code != RefusalCode.RecordChanged.wire || next == null) throw failure
            checkCurrent()
            // The other picker may already have registered this exact model.
            if (read() != next) throw failure
            next
        }
        checkCurrent()
        return kept
    }

    suspend fun use(
        file: String,
        previous: AskModelConfig?,
        ready: () -> Boolean,
        retire: () -> Unit,
    ): AskModelConfig.OnDevice {
        checkCurrent(ready())
        val next = AskModelConfig.OnDevice(file, (previous as? AskModelConfig.OnDevice)?.thinking)
        val saved = update(previous, next)
        checkCurrent(saved == next && ready())
        retire()
        return next
    }

    suspend fun use(context: Context, target: SmallModel, previous: AskModelConfig?) = use(
        target.file, previous,
        ready = { AskModelDownloader.isReady(target) },
        retire = { AskModelDownloader.keepOnly(context, target) },
    )

    suspend fun remove(file: String, selected: () -> Boolean, removeDownload: () -> Unit): AskModelConfig? {
        checkCurrent(selected())
        val previous = read()
        checkCurrent(selected())
        val next = if (previous?.onDeviceFile == file) update(previous, null) else previous
        checkCurrent(selected())
        removeDownload()
        return next
    }

    suspend fun test(
        candidate: AskModelConfig.Address,
        previous: AskModelConfig?,
        stillTesting: () -> Boolean,
        start: suspend () -> String,
        poll: suspend (String) -> Double?,
    ): Pair<AskModelConfig.Address, Double> {
        checkCurrent(stillTesting())
        val test = start()
        repeat(600) {
            delay(200L)
            checkCurrent(stillTesting())
            val seconds = poll(test) ?: return@repeat
            checkCurrent(stillTesting())
            val kept = update(previous, candidate) as? AskModelConfig.Address ?: unreadable("model")
            checkCurrent(stillTesting())
            return kept to seconds
        }
        throw CoreRefusal(RefusalCode.AskTooSlow.wire, "Model test timed out", null)
    }
}

internal object AskModelFiles {
    /** Only regular, completed model files. A pending replacement, a
     * directory or a link must never cause us to remove an active file. */
    fun superseded(folder: File, file: String, bytes: Long): List<File> = runCatching {
        val parent = folder.canonicalFile
        val models = parent.listFiles().orEmpty().filter {
            it.extension.equals("gguf", ignoreCase = true) && !it.isHidden && it.isFile && it.canonicalFile == it
        }
        if (bytes <= 0 || models.none { it.name == file && it.length() == bytes }) emptyList()
        else models.filter { it.name != file }
    }.getOrDefault(emptyList())
}

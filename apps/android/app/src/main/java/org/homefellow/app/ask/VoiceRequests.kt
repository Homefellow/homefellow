package org.homefellow.app.ask

import android.content.Context
import kotlin.coroutines.coroutineContext
import kotlinx.coroutines.ensureActive
import org.homefellow.app.core.AssetLists
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.unreadable
import org.homefellow.app.screen.Listening
import org.json.JSONObject

internal object VoiceRequests {
    fun catalog(memoryBytes: Long?, is32BitArm: Boolean, hasHomeNode: Boolean) = CoreRead(
        CoreOperation.VoiceCatalog,
        buildMap {
            put("platform", "android")
            if (memoryBytes != null) put("memory_bytes", memoryBytes)
            put("is_32bit_arm", is32BitArm)
            put("has_home_node", hasHomeNode)
        },
        VoiceCatalogReply::fromJson,
    )

    private fun settingsReply(reply: JSONObject): VoiceSettings =
        VoiceSettings.fromJson(reply.optJSONObject("settings") ?: unreadable("settings"))

    val settings = CoreRead(CoreOperation.VoiceSettings, emptyMap(), ::settingsReply)

    fun setSettings(settings: VoiceSettings?) = CoreEffect(
        CoreOperation.SetVoiceSettings, mapOf("settings" to settings?.toWire()), ::settingsReply,
    )

    val keyterms = CoreRead(CoreOperation.VoiceKeyterms, emptyMap()) { it.voiceStrings("keyterms") }

    fun spoken(text: String, finish: Boolean, previous: String? = null) = CoreRead(
        CoreOperation.VoicePrepareSpoken,
        buildMap {
            put("text", text)
            put("finish", finish)
            if (!previous.isNullOrBlank()) put("previous", previous)
        },
        VoiceSpokenReply::fromJson,
    )
}

internal fun JSONObject.voiceStrings(key: String): List<String> {
    val values = optJSONArray(key) ?: unreadable(key)
    return List(values.length()) { index -> values.opt(index) as? String ?: unreadable(key) }
}

/** Use the same foreground, microphone and installed-model rules for the
 * personal chat and the Family Screen. Neither resumes a closed session. */
internal suspend fun VoiceSessionController.configureDevice(
    context: Context,
    installed: Set<String>,
    homeNode: Boolean,
    settings: VoiceSettings,
    fetch: suspend (CoreRead<VoiceCatalogReply>) -> VoiceCatalogReply,
    submit: (String) -> Unit,
) {
    coroutineContext.ensureActive()
    if (!RustVoiceAudioRuntime.available) {
        configure(settings, VoiceAssetPaths())
        return
    }
    val request = VoiceRequests.catalog(
        SmallModel.totalRamBytes(context).takeIf { it > 0L }, !SmallModel.is64BitDevice(), homeNode,
    )
    val catalog = runCatching { fetch(request) }.getOrNull()
    coroutineContext.ensureActive()
    val assets = VoiceAssetPaths.resolve(
        context, catalog?.plan, catalog?.models ?: AssetLists.voiceModels(context).models, installed,
    )
    configure(settings, assets)
    if (!Listening.hasPermission(context)) {
        releaseAll()
    } else if (settings.wakeWordEnabled && assets.hasWakeWord && assets.hasStt && state.value.phase == VoiceTurnPhase.Idle) {
        startWakeWord(submit)
    }
}

package org.homefellow.app.settings

import org.homefellow.app.BuildConfig
import org.homefellow.app.NearRequests
import org.homefellow.app.nearFileIds
import org.homefellow.app.core.read
import org.homefellow.app.core.perform
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.save
import android.util.Base64
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.NearJoiner
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.json.JSONArray
import org.json.JSONObject
import uniffi.homefellow_ffi.NearException
import uniffi.homefellow_ffi.NearLink
import uniffi.homefellow_ffi.NearProgress
import uniffi.homefellow_ffi.nearCleanTemp
import uniffi.homefellow_ffi.nearConnect
import uniffi.homefellow_ffi.nearParseCode

internal fun matchesRelay(canonicalCode: String, expected: String): Boolean = runCatching {
    val bytes = kotlin.io.encoding.Base64.UrlSafe.withPadding(kotlin.io.encoding.Base64.PaddingOption.ABSENT)
        .decode(canonicalCode.removePrefix("hfnear2:"))
    JSONObject(bytes.decodeToString()).opt("r") == expected
}.getOrDefault(false)

/**
 * Admitting side of the side-by-side iroh pairing conversation (`docs/formats.md` section 16,
 * matching `ios/Homefellow/Core/Phone/NearConversation.swift`):
 *
 * 1. Parses `hfnear2:` code via UniFFI `nearParseCode` and connects via `nearConnect`.
 * 2. Receives `hello`, runs `near_check`, sends `nonce`, shows 6-digit code & waits for grown-up approval.
 * 3. Runs `admit_near`, sends `invite` (with person/shared metadata), sends the sealed copy file with live progress.
 * 4. Receives `owed`, runs `near_files`, sends `files` header + each photo file, receives `all_here`.
 * 5. On mid-transfer failure after admission, checks `near_joined` and cancels the invite (`cancel_near`) if unused.
 */
internal class NearAdmitter(
    private val core: Core,
    private val tempRoot: File,
    private val householdName: String,
) {
    @Volatile
    private var activeLink: NearLink? = null

    fun cancel() {
        runCatching { activeLink?.finish() }
        runCatching { activeLink?.close() }
        activeLink = null
    }

    suspend fun run(
        codeText: String,
        defaultAdult: Boolean = true,
        awaitApproval: suspend (NearCheckInfo) -> Boolean,
        selectedWhose: () -> NearAdmitWhose?,
        onStage: (NearAdmitStage) -> Unit,
    ) {
        onStage(NearAdmitStage.Finding)
        val parsed = try {
            withContext(Dispatchers.Default) { nearParseCode(codeText.trim()) }
        } catch (e: NearException) {
            onStage(NearAdmitStage.Failed(NearJoiner.wordsFor(e)))
            return
        }

        // Inspect the canonical code emitted by Rust. Omission means the public relay.
        if (BuildConfig.ISOLATED && !matchesRelay(parsed.text, BuildConfig.NEAR_RELAY)) {
            onStage(NearAdmitStage.Failed("Use a side-by-side code from the same build."))
            return
        }

        val secretB64 = Base64.encodeToString(parsed.secret, Base64.NO_WRAP)
        val workDir = File(tempRoot, "near-admit-${System.nanoTime()}").apply { mkdirs() }
        var link: NearLink? = null
        var admitted = false
        var isJoin = false
        var heardOwed = false
        var peerDeviceId: String? = null

        try {
            link = withContext(Dispatchers.IO) {
                nearConnect(parsed.text, timeoutSecs = 30u, relayOnly = false)
            }
            activeLink = link

            val helloMsg = JSONObject(withContext(Dispatchers.IO) { link.recvSay("hello") })
            val helloB64 = helloMsg.optionalText("hello")
                ?: throw NearException.Refused("framing")

            val check = try {
                core.read(NearRequests.check(helloB64, secretB64))
            } catch (e: Exception) {
                runCatching {
                    withContext(Dispatchers.IO) {
                        link.sendSay(JSONObject().put("kind", "failed").put("why", "It couldn't be added.").toString())
                    }
                }
                throw e
            }
            peerDeviceId = check.device

            val nonceB64 = check.nonce
            withContext(Dispatchers.IO) {
                link.sendSay(JSONObject().put("kind", "nonce").put("nonce", nonceB64).toString())
            }

            val formattedDigits = SettingsRules.formatDigits(check.confirmation)
            onStage(NearAdmitStage.Asking(check = check, formattedDigits = formattedDigits))

            val approved = awaitApproval(check)
            if (!approved) {
                runCatching {
                    withContext(Dispatchers.IO) {
                        link.sendSay(JSONObject().put("kind", "no").toString())
                    }
                }
                onStage(NearAdmitStage.Idle)
                return
            }

            val whose = if (check.belongs) null else selectedWhose()
            val admitAdult = whose?.admitAsAdult ?: defaultAdult
            val copyPath = File(workDir, "copy").absolutePath

            val made = core.perform(NearRequests.admit(helloB64, secretB64, admitAdult, copyPath))
            val inviteSealed = made.invite

            isJoin = inviteSealed != null
            if (isJoin) {
                admitted = true
                onStage(NearAdmitStage.Admitted)
            }

            val invitePayload = JSONObject().apply {
                put("kind", "invite")
                put("invite_sealed", inviteSealed ?: JSONObject.NULL)
                whose?.wireFields()?.forEach { (k, v) -> put(k, v) }
            }
            withContext(Dispatchers.IO) {
                link.sendSay(invitePayload.toString())
            }

            val progress = object : NearProgress {
                override fun onProgress(have: ULong, total: ULong, label: String) {
                    onStage(NearAdmitStage.SendingCopy(have.toLong(), total.toLong()))
                }
            }
            withContext(Dispatchers.IO) {
                link.sendFile(
                    path = made.copy.path,
                    total = made.copy.length.toULong(),
                    sha256Hex = made.copy.sha256,
                    label = householdName,
                    progress = progress,
                )
            }

            // From here, the new device has the invite & household copy. Now transfer owed photos.
            val owedMsg = JSONObject(withContext(Dispatchers.IO) { link.recvSay("owed") })
            heardOwed = true
            val owedIds = owedMsg.nearFileIds("files")
            val batch = if (owedIds.isEmpty()) NearRequests.Photos(emptyList(), emptyList())
                else core.perform(NearRequests.preparePhotos(owedIds, workDir.absolutePath))

            withContext(Dispatchers.IO) {
                link.sendSay(
                    JSONObject()
                        .put("kind", "files")
                        .put("count", batch.files.size)
                        .put("not_held", JSONArray(batch.notHeld))
                        .toString(),
                )
            }

            onStage(NearAdmitStage.SendingPhotos(0, batch.files.size))
            batch.files.forEachIndexed { idx, file ->
                withContext(Dispatchers.IO) {
                    link.sendFile(
                        path = file.path,
                        total = file.length.toULong(),
                        sha256Hex = file.sha256,
                        label = "photo",
                        progress = null,
                    )
                }
                onStage(NearAdmitStage.SendingPhotos(idx + 1, batch.files.size))
            }

            runCatching {
                withContext(Dispatchers.IO) { link.recvSay("all_here") }
            }

            // Persist shared device settings (name + family screen on) across the household.
            if (whose is NearAdmitWhose.Shared) {
                val change = DeviceChange(
                    shared = true, familyScreen = true, name = whose.name.trim().takeIf { it.isNotEmpty() },
                )
                runCatching {
                    core.save(DeviceRequests.change(check.device, change))
                }
            }

            onStage(NearAdmitStage.Done(deviceId = check.device, refilled = check.belongs, whose = whose))
        } catch (ce: CancellationException) {
            if (admitted && isJoin && !heardOwed) {
                runCatching { core.perform(NearRequests.cancel) }
            }
            throw ce
        } catch (e: Exception) {
            if (admitted && isJoin) {
                if (heardOwed) {
                    onStage(
                        NearAdmitStage.Failed(
                            "That device has your home, but not every photo came across. Scan again from Devices to bring the rest.",
                        ),
                    )
                } else {
                    val alreadyJoined = peerDeviceId?.let { id ->
                        runCatching { core.perform(NearRequests.joined(id)) }.getOrDefault(false)
                    } ?: false
                    if (alreadyJoined) {
                        onStage(
                            NearAdmitStage.Failed(
                                org.homefellow.app.setup.NearWords.JOINED_WITHOUT_ALL,
                            ),
                        )
                    } else {
                        runCatching { core.perform(NearRequests.cancel) }
                        onStage(
                            NearAdmitStage.Failed(
                                org.homefellow.app.setup.NearWords.STOPPED_AFTER_ADMITTING,
                            ),
                        )
                    }
                }
            } else {
                val msg = when (e) {
                    is NearException -> NearJoiner.wordsFor(e)
                    is CoreRefusal -> e.friendlyMessage()
                    else -> "The connection dropped. Try again — what already came across is kept."
                }
                // Send a link instead, only when the other device never showed up (iOS `NearSendSheet`).
                val offerLink = e is NearException.NotFound
                onStage(NearAdmitStage.Failed(msg, offerLinkFallback = offerLink))
            }
        } finally {
            runCatching { link?.finish() }
            runCatching { link?.close() }
            activeLink = null
            workDir.deleteRecursively()
            nearCleanTemp(tempRoot.absolutePath, 86_400uL)
        }
    }
}

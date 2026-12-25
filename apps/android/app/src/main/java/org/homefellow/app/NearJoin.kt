package org.homefellow.app

import org.homefellow.app.core.read
import org.homefellow.app.core.save
import org.homefellow.app.core.perform
import org.homefellow.app.core.optionalText
import org.homefellow.app.core.flagField
import org.homefellow.app.core.countField
import org.homefellow.app.settings.SettingsRules
import org.homefellow.app.setup.DeviceKind
import android.util.Base64
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.homefellow.app.core.Core
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.Enrollment
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage
import org.homefellow.app.core.userFacingMessage
import org.homefellow.app.core.Household
import org.json.JSONArray
import org.json.JSONObject
import uniffi.homefellow_ffi.NearException
import uniffi.homefellow_ffi.NearLink
import uniffi.homefellow_ffi.NearListener
import uniffi.homefellow_ffi.NearProgress
import uniffi.homefellow_ffi.QrMatrix
import uniffi.homefellow_ffi.nearCleanTemp
import uniffi.homefellow_ffi.nearQrMatrix
import uniffi.homefellow_ffi.nearStartListener

/** Live state of reverse joining on this Android device (docs/formats.md section 16). */
sealed interface NearJoinState {
    data object Idle : NearJoinState
    data object Starting : NearJoinState
    data class Showing(val code: String, val qr: QrMatrix) : NearJoinState
    data class AskingOther(val digits: String?) : NearJoinState
    data class Copy(val have: Long, val total: Long) : NearJoinState
    data object Loading : NearJoinState
    data class Photos(val done: Int, val of: Int) : NearJoinState
    data class Failed(val words: String) : NearJoinState
    /** The household came across: "The Riveras' home is here.", with the photos that didn't come, and Next. */
    data class Arrived(val household: String?, val photosOwed: Int) : NearJoinState
}

/** Where a phone goes after "The Riveras' home is here." and Next (iOS `JoinScreen.nearArrived`). */
object NearArrival {
    enum class Next { FamilyScreen, WhichOne, Today, Calendars }

    /** An unavailable or incomplete reading cannot opt someone into calendar setup. */
    internal fun next(device: DeviceAccess?): Next? {
        if (device == null || !device.member) return null
        return next(device.familyScreen || device.shared, device.phase == HomeState.Phase.PersonNeeded, device.role == "child")
    }

    fun next(screenOrShared: Boolean, personNeeded: Boolean, isChild: Boolean): Next = when {
        screenOrShared -> Next.FamilyScreen
        personNeeded -> Next.WhichOne
        isChild -> Next.Today
        else -> Next.Calendars
    }

    /** The photos still owed after the transfer: those asked for that weren't taken in. */
    fun photosOwed(asked: Int, taken: Int): Int = (asked - taken).coerceAtLeast(0)
}

/** A second receipt for the same photo cannot count as the next photo. */
internal class NearPhotos(ids: List<String>) {
    private val expected = ids.toSet()
    private val taken = mutableSetOf<String>()
    val owed: Int get() = NearArrival.photosOwed(expected.size, taken.size)

    fun requested(id: String) = id in expected

    fun received(id: String) {
        if (requested(id)) taken.add(id)
    }
}

/** Parsed fields from the peer's `invite` message, safely avoiding `"null"` strings from JSON null. */
data class NearInviteInfo(
    val inviteSealed: String?,
    val isShared: Boolean,
    val assignedName: String,
    val assignedPerson: String?,
)

/**
 * Shows an `hfnear2:` QR code over iroh (direct LAN first, `relay.homefellow.org` fallback) and runs the
 * side-by-side join conversation with a grown-up's phone (iPhone or Android).
 */
class NearJoiner(
    private val core: Core,
    private val tempDir: File,
    private val deviceName: String,
    private val relayUrl: String? = null,
) {
    @Volatile
    private var listener: NearListener? = null

    /** Photos asked for in the last transfer that didn't come in (said on the arrival screen). */
    @Volatile
    var photosOwed: Int = 0
        private set

    fun stop() {
        listener?.stop()
        listener = null
    }

    suspend fun run(onState: (NearJoinState) -> Unit, onCodeReady: (String) -> Unit = {}): Boolean {
        if (!Enrollment.current.allowsNearJoin) {
            onState(NearJoinState.Failed("Side-by-side setup is off in this test build. Use an invite link instead."))
            return false
        }
        onState(NearJoinState.Starting)
        tempDir.mkdirs()
        nearCleanTemp(tempDir.path, 86_400uL)
        var link: NearLink? = null
        try {
            val l = withContext(Dispatchers.IO) {
                val selected = BuildConfig.NEAR_RELAY.takeIf { it.isNotEmpty() } ?: relayUrl
                nearStartListener(relayUrl = selected, loopbackOnly = false, relayOnly = false)
            }
            listener = l
            val codeText = l.code()
            val secret = l.secret()
            val qr = withContext(Dispatchers.Default) { nearQrMatrix(codeText) }
            onCodeReady(codeText)
            onState(NearJoinState.Showing(codeText, qr))

            val secretB64 = Base64.encodeToString(secret, Base64.NO_WRAP)
            val helloB64 = core.perform(NearRequests.hello(deviceName, secretB64))

            val limits = try {
                core.read(NearRequests.limits)
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                null
            }
            val copyCap = limits?.copyBytes?.let { sealedCap(it) } ?: ((1L shl 30) + (8L shl 20))
            val fileCap = limits?.fileBytes?.let { sealedCap(it) } ?: (11L shl 20)

            link = withContext(Dispatchers.IO) { l.accept(600u) }

            withContext(Dispatchers.IO) {
                link.sendSay(JSONObject().put("kind", "hello").put("hello", helloB64).toString())
            }
            onState(NearJoinState.AskingOther(digits = null))

            val nonceMsg = JSONObject(withContext(Dispatchers.IO) { link.recvSay("nonce") })
            val nonceB64 = nonceMsg.optionalText("nonce")
            if (nonceB64.isNullOrEmpty()) throw NearException.Refused("framing")
            val digits = core.read(NearRequests.confirmation(helloB64, secretB64, nonceB64))
            onState(NearJoinState.AskingOther(digits = SettingsRules.formatDigits(digits)))

            val inviteMsg = JSONObject(withContext(Dispatchers.IO) { link.recvSay("invite") })
            val inviteInfo = parseInvite(inviteMsg, deviceName)

            val progress = object : NearProgress {
                override fun onProgress(have: ULong, total: ULong, label: String) {
                    onState(NearJoinState.Copy(have.toLong(), total.toLong()))
                }
            }
            val copy = withContext(Dispatchers.IO) {
                link.receiveFile(tempDir.path, copyCap.toULong(), progress)
            }
            onState(NearJoinState.Loading)

            try {
                core.save(NearRequests.load(inviteInfo, copy.path, DeviceKind.type))
            } catch (e: CancellationException) {
                File(copy.path).delete()
                throw e
            } catch (e: Exception) {
                val alreadyIn = inviteInfo.inviteSealed != null && try {
                    core.read(NearRequests.amMember)
                } catch (ce: CancellationException) {
                    throw ce
                } catch (_: Exception) {
                    false
                }
                if (!alreadyIn) {
                    File(copy.path).delete()
                    try {
                        withContext(Dispatchers.IO) {
                            link.sendSay(JSONObject().put("kind", "failed").put("why", "Couldn't load the household.").toString())
                        }
                    } catch (ce: CancellationException) {
                        throw ce
                    } catch (_: Exception) {
                    }
                    throw e
                }
            }
            File(copy.path).delete()

            // Household is here; fetch any photos owed over the same channel (failures here don't undo joining).
            try {
                val owed = core.read(NearRequests.owed(refill = inviteInfo.inviteSealed == null))
                val photos = NearPhotos(owed)
                photosOwed = photos.owed
                withContext(Dispatchers.IO) {
                    link.sendSay(JSONObject().put("kind", "owed").put("files", JSONArray(owed)).toString())
                }
                val filesMsg = JSONObject(withContext(Dispatchers.IO) { link.recvSay("files") })
                val count = minOf(filesMsg.countField("count"), owed.size.toLong()).toInt()
                val notHeld = if (filesMsg.has("not_held")) {
                    filesMsg.nearFileIds("not_held").filter(photos::requested)
                } else emptyList()
                if (notHeld.isNotEmpty()) {
                    try {
                        core.save(NearRequests.notHeld(notHeld))
                    } catch (ce: CancellationException) {
                        throw ce
                    } catch (_: Exception) {
                    }
                }
                if (count > 0) {
                    onState(NearJoinState.Photos(0, count))
                    var tookAny = false
                    for (i in 0 until count) {
                        val f = withContext(Dispatchers.IO) { link.receiveFile(tempDir.path, fileCap.toULong(), null) }
                        try {
                            val id = core.save(NearRequests.takePhoto(f.path))
                            tookAny = true
                            photos.received(id)
                            photosOwed = photos.owed
                        } catch (ce: CancellationException) {
                            File(f.path).delete()
                            throw ce
                        } catch (_: Exception) {
                        }
                        File(f.path).delete()
                        onState(NearJoinState.Photos(i + 1, count))
                    }
                    if (tookAny) Household.photosChanged()
                }
                withContext(Dispatchers.IO) {
                    link.sendSay(JSONObject().put("kind", "all_here").toString())
                }
            } catch (ce: CancellationException) {
                throw ce
            } catch (_: Exception) {
                // Photo transfer errors don't undo joining; fetch_files will retry over the mailbox.
            }
            return true
        } catch (ce: CancellationException) {
            throw ce
        } catch (e: NearException) {
            onState(NearJoinState.Failed(wordsFor(e)))
            return false
        } catch (e: CoreRefusal) {
            onState(NearJoinState.Failed(e.friendlyMessage(CoreAction.Joining)))
            return false
        } catch (e: Exception) {
            onState(NearJoinState.Failed(e.userFacingMessage("The connection stopped. Try again.", CoreAction.Joining)))
            return false
        } finally {
            link?.finish()
            link?.close()
            listener?.stop()
            listener = null
            nearCleanTemp(tempDir.path, 0uL)
        }
    }

    companion object {
        private fun sealedCap(bytes: Long): Long = bytes + bytes / 64L + (1L shl 20)

        fun parseInvite(inviteMsg: JSONObject, fallbackDeviceName: String): NearInviteInfo {
            val inviteSealed = inviteMsg.optionalText("invite_sealed")
            val isShared = inviteMsg.has("shared") && inviteMsg.flagField("shared")
            val personName = inviteMsg.optionalText("person_name")
            val explicitName = inviteMsg.optionalText("name")
            val assignedName = when {
                explicitName != null -> explicitName
                !isShared && personName != null -> "${possessive(personName)} $fallbackDeviceName"
                else -> fallbackDeviceName
            }
            val assignedPerson = inviteMsg.optionalText("person")
            return NearInviteInfo(inviteSealed, isShared, assignedName, assignedPerson)
        }

        private fun possessive(name: String): String =
            if (name.endsWith("s", ignoreCase = true)) "$name'" else "$name's"

        /** Each failure's sentence, in the iPhone's words (iOS `NearFailure.words`). */
        fun wordsFor(e: NearException): String = when (e) {
            is NearException.NotFound -> "The other device didn't show up. Check both are online and try again, or send a link instead."
            is NearException.NoOneCame -> "No phone has connected yet. Try again, or open a link you were sent."
            is NearException.Declined -> "The other phone said no."
            is NearException.WrongCode, is NearException.InvalidCode -> "That code didn't match. Scan the code on the other device again."
            is NearException.Cut -> "The connection dropped. Try again — what already came across is kept."
            is NearException.Damaged -> "Something arrived damaged. Try again."
            is NearException.OtherSide -> e.why.ifBlank { "The other device couldn't go on. Try again." }
            is NearException.Refused -> "The other device couldn't go on. Try again."
            else -> "The other device couldn't go on. Try again."
        }
    }
}

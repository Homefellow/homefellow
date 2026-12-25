package org.homefellow.app.settings

import android.app.KeyguardManager
import android.content.Context
import android.os.Build
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import org.homefellow.app.HomeState
import org.homefellow.app.access
import org.homefellow.app.screen.findActivity

/** Remember who opened the system prompt, including a switch away and back. */
internal class RecoveryUnlock(state: HomeState) {
    private val access = state.access
    private val generation = state.accessGeneration

    fun isCurrent(now: HomeState): Boolean =
        access.personal && generation == now.accessGeneration && access == now.access
}

/**
 * Reusable AndroidX BiometricPrompt helper. It never falls through to showing what it guards ([gate]).
 *
 * Uses `BIOMETRIC_STRONG or DEVICE_CREDENTIAL` on Android 11+ (API 30+), and falls back to
 * [KeyguardManager.isDeviceSecure] + `setDeviceCredentialAllowed(true)` on Android 6–10 (API 23–29)
 * where `canAuthenticate(BIOMETRIC_STRONG or DEVICE_CREDENTIAL)` returns `BIOMETRIC_ERROR_UNSUPPORTED`.
 */
internal object SettingsBiometric {
    fun hasDeviceLock(context: Context): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val authenticators = BiometricManager.Authenticators.BIOMETRIC_STRONG or
                BiometricManager.Authenticators.DEVICE_CREDENTIAL
            return BiometricManager.from(context).canAuthenticate(authenticators) == BiometricManager.BIOMETRIC_SUCCESS
        }
        val km = context.getSystemService(Context.KEYGUARD_SERVICE) as? KeyguardManager
        return km?.isDeviceSecure == true
    }

    /** What the unlock does before showing something guarded. */
    sealed class Gate {
        /** Ask with the system prompt. */
        data object Prompt : Gate()

        /** Nothing to ask with, and this may open without it (iOS: a phone with no passcode shows an account number). */
        data object Open : Gate()

        /** Can't ask, so it stays hidden; [words] say what to do. */
        data class Refuse(val words: String) : Gate()
    }

    /** "Set a screen lock …" for something that never opens without one, the recovery words. */
    val NEEDS_SCREEN_LOCK: String
        get() = "Set a screen lock on this ${org.homefellow.app.ThisDevice.word} first (Settings, Security), then come back to see them."
    const val COULDNT_ASK = "Couldn't ask for your screen lock. Try again."

    /**
     * Decides the unlock, never falling through to showing: with no activity to ask from, it refuses; with no
     * screen lock, it opens only when [openWithoutLock] (an account number, as the iPhone does), and otherwise
     * refuses with [NEEDS_SCREEN_LOCK] (the recovery words).
     */
    fun gate(hasActivity: Boolean, hasLock: Boolean, openWithoutLock: Boolean): Gate = when {
        !hasActivity -> Gate.Refuse(COULDNT_ASK)
        !hasLock -> if (openWithoutLock) Gate.Open else Gate.Refuse(NEEDS_SCREEN_LOCK)
        else -> Gate.Prompt
    }

    /**
     * Asks for the fingerprint, face or screen lock, and calls [onSuccess] only once it's given (or, with
     * [openWithoutLock], when the phone has no lock at all). Anything else, a missing lock, a prompt that can't
     * start or fails, calls [onError] with what to do; a cancel says nothing. Never shows by default.
     */
    fun authenticate(
        context: Context,
        title: String,
        subtitle: String,
        onSuccess: () -> Unit,
        onError: (String) -> Unit = {},
        openWithoutLock: Boolean = false,
        onCancel: () -> Unit = {},
    ) {
        val activity = context.findActivity() as? FragmentActivity
        val hasLock = activity != null && if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val authenticators = BiometricManager.Authenticators.BIOMETRIC_STRONG or
                BiometricManager.Authenticators.DEVICE_CREDENTIAL
            BiometricManager.from(activity).canAuthenticate(authenticators) == BiometricManager.BIOMETRIC_SUCCESS
        } else {
            hasDeviceLock(activity)
        }
        when (val gate = gate(hasActivity = activity != null, hasLock = hasLock, openWithoutLock = openWithoutLock)) {
            Gate.Open -> {
                onSuccess()
                return
            }
            is Gate.Refuse -> {
                onError(gate.words)
                return
            }
            Gate.Prompt -> Unit
        }
        activity ?: return
        val executor = ContextCompat.getMainExecutor(activity)
        val prompt = BiometricPrompt(
            activity,
            executor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    onSuccess()
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    if (errorCode != BiometricPrompt.ERROR_USER_CANCELED &&
                        errorCode != BiometricPrompt.ERROR_NEGATIVE_BUTTON
                    ) {
                        onError(errString.toString().ifBlank { "Couldn't verify your identity." })
                    } else {
                        onCancel()
                    }
                }
            },
        )
        val infoBuilder = BiometricPrompt.PromptInfo.Builder()
            .setTitle(title)
            .setSubtitle(subtitle)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            infoBuilder.setAllowedAuthenticators(
                BiometricManager.Authenticators.BIOMETRIC_STRONG or
                    BiometricManager.Authenticators.DEVICE_CREDENTIAL,
            )
        } else {
            @Suppress("DEPRECATION")
            infoBuilder.setDeviceCredentialAllowed(true)
        }
        runCatching { prompt.authenticate(infoBuilder.build()) }
            .onFailure { onError(COULDNT_ASK) }
    }
}

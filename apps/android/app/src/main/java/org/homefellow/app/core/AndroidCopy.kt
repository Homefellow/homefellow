package org.homefellow.app.core

import android.content.Context
import android.os.Build
import android.os.UserManager
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream
import org.homefellow.app.BuildConfig
import uniffi.homefellow_ffi.OpenException

/** All paths are in this app's no-backup folder. Acknowledged external backups,
 * shared documents and the model weights are outside the reset. */
internal class AndroidCopy(
    private val app: Context,
    private val pause: () -> Unit,
    private val clearPreferences: () -> Unit,
    private val sealer: KeystoreSealer = KeystoreSealer(),
) : CopyStorage<Core> {
    private val base get() = app.noBackupFilesDir
    private val marker get() = File(base, "reset-in-progress")

    override fun open(): Core {
        val keys = AndroidKeychain(File(base, "keys"), sealer)
        return try {
            Core(File(base, "household"), keys, HttpTransport(), BuildConfig.HTTPS_ONLY)
        } catch (failure: OpenException.Failed) {
            val unlocked = Build.VERSION.SDK_INT < 24 || app.getSystemService(UserManager::class.java)?.isUserUnlocked == true
            val lost = unlocked && when (keys.failureStatus) {
                AndroidKeychain.STATUS_DAMAGED -> true
                AndroidKeychain.STATUS_KEYSTORE_MISSING -> sealer.aliasMissing()
                else -> false
            }
            throw OpenFailure(classifyOpen(failure, lost))
        }
    }

    override fun interrupted(): Boolean {
        // A read failure is different from an absent marker.
        return checkNotNull(base.list()).contains(marker.name)
    }

    override fun markReset() {
        check(marker.createNewFile())
        FileOutputStream(marker).use { it.fd.sync() }
        flush()
    }

    override fun pauseWork() = pause()

    override fun clearLocalCopy() {
        check(interrupted())
        val root = base.canonicalFile
        for (name in listOf("setup-photos", "household", "keys")) removeLocalTree(File(root, name))
        removeLocalTree(File(app.filesDir.canonicalFile, "resting_photos"))
        for (name in listOf("hub-photos", "card-kit-originals", "photos-upload")) {
            removeLocalTree(File(app.cacheDir.canonicalFile, name))
        }
        flush()
        sealer.delete()
        clearPreferences()
    }

    override fun finishReset() {
        check(marker.delete())
        flush()
    }

    private fun flush() {
        val fd = Os.open(base.path, OsConstants.O_RDONLY, 0)
        try {
            Os.fsync(fd)
        } finally {
            Os.close(fd)
        }
    }
}

/** Never follow symlinks or interpret a directory that could not be listed as empty. */
internal fun removeLocalTree(path: File) {
    if (!checkNotNull(path.parentFile?.list()).contains(path.name)) return
    fun remove(item: File) {
        check(item.absoluteFile == item.canonicalFile)
        if (item.isDirectory) checkNotNull(item.listFiles()).forEach(::remove)
        check(item.delete() && !item.exists())
    }
    remove(path)
}

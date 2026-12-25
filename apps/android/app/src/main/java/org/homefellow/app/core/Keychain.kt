package org.homefellow.app.core

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream
import java.security.KeyStore
import java.util.concurrent.ConcurrentHashMap
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import uniffi.homefellow_ffi.Keychain
import uniffi.homefellow_ffi.KeychainException

/**
 * The device's keys for the core, kept as files sealed with a key in the Android Keystore. The Keystore key never
 * leaves the device's secure hardware (where it has some) and can't be exported; the files are in the app's
 * no-backup folder, so neither they nor the key go into a backup.
 *
 * Each item is one file: a 12-byte nonce, then the item sealed with AES-256-GCM, its name as the associated data
 * (so one item's file can't stand in for another's).
 *
 * Android has nothing like iCloud Keychain's syncing for an app's own keys, so an item kept "following the person"
 * (`recovery_key`) is kept on this device like any other, and [follows] always answers false.
 */
class AndroidKeychain internal constructor(
    private val folder: File,
    private val sealer: ItemSealer,
) : Keychain {
    constructor(folder: File) : this(folder, KeystoreSealer())

    /** One lock per keys folder for the whole process, so writes from any instance never interleave. */
    private val lock: Any = locks.getOrPut(folder.absoluteFile.path) { Any() }

    init {
        check(folder.isDirectory || folder.mkdirs()) { "Cannot open key storage" }
    }

    /** Only a locally observed damaged item or a confirmed missing alias
     * distinguishes lost keys from a locked device or a transient read error. */
    @Volatile internal var failureStatus: Long? = null
        private set

    private fun file(name: String): File {
        require(name.isNotEmpty() && name.all { it.isLetterOrDigit() || it == '_' || it == '-' }) { "bad item name" }
        return File(folder, name)
    }

    /** Sealed items on disk; a write's scratch file (ends `.new`) never counts. */
    private fun hasExistingSealedItems(): Boolean =
        folder.listFiles()?.any { it.isFile && !it.name.endsWith(TMP_SUFFIX) } == true

    private fun ensureKeyForWrite() {
        if (sealer.hasKey()) return
        // Never auto-wipe `noBackupFilesDir/keys/` or silently mint a new Keystore key while sealed key files
        // still exist (that could destroy the only local copy of `recovery_key` during a transient Keystore
        // error). Refuse cleanly so the UI surfaces Retry + explicit user-confirmed Reset.
        if (hasExistingSealedItems()) {
            throw KeychainException.Failed(STATUS_KEYSTORE_MISSING)
        }
        sealer.createKey()
    }

    private inline fun <T> guarded(code: Long, body: () -> T): T =
        try {
            body()
        } catch (e: KeychainException) {
            failureStatus = (e as? KeychainException.Failed)?.status
            throw e
        } catch (e: Exception) {
            throw KeychainException.Failed(code)
        }

    override fun get(name: String): ByteArray? = guarded(STATUS_READ) {
        val f = file(name)
        if (!f.exists()) return@guarded null
        if (!sealer.hasKey()) throw KeychainException.Failed(STATUS_KEYSTORE_MISSING)
        val sealed = f.readBytes()
        // Fail closed: a short item is reported, never treated as absent (it may stand for the only copy of a key).
        if (sealed.size < NONCE + TAG) throw KeychainException.Failed(STATUS_DAMAGED)
        sealer.open(name, sealed)
    }

    /**
     * Writes the sealed item durably and atomically: into a scratch file of its own (two writers never share one),
     * flushed to storage, then renamed over the item and the folder flushed. A crash or power cut at any point
     * leaves either the old item or the new one, never a short or empty file (a rename that isn't preceded by a
     * flush can leave a zero-length file after a power cut on ext4/f2fs).
     */
    override fun put(name: String, bytes: ByteArray) = guarded(STATUS_WRITE) {
        val f = file(name)
        synchronized(lock) {
            ensureKeyForWrite()
            val sealed = sealer.seal(name, bytes)
            if (sealed.size < NONCE + TAG) throw KeychainException.Failed(STATUS_WRITE)
            val tmp = File.createTempFile("$name.", TMP_SUFFIX, folder)
            try {
                FileOutputStream(tmp).use { out ->
                    out.write(sealed)
                    out.flush()
                    out.fd.sync()
                }
                if (!tmp.renameTo(f)) throw KeychainException.Failed(STATUS_WRITE)
                syncFolder(folder)
            } finally {
                if (tmp.exists()) tmp.delete()
            }
        }
    }

    override fun delete(name: String) = guarded(STATUS_WRITE) {
        val f = file(name)
        synchronized(lock) {
            if (f.exists() && !f.delete()) throw KeychainException.Failed(STATUS_WRITE)
        }
    }

    override fun putFollowing(name: String, bytes: ByteArray) = put(name, bytes)

    override fun follows(name: String): Boolean = false

    companion object {
        internal const val KEYSTORE = "AndroidKeyStore"
        internal const val ALIAS = "homefellow-device-items"
        internal const val NONCE = 12
        internal const val TAG = 16
        private const val TMP_SUFFIX = ".new"
        private val locks = ConcurrentHashMap<String, Any>()

        /** Flushes the folder's entries (the rename) to storage; best effort, as not every system allows it. */
        private fun syncFolder(folder: File) {
            runCatching {
                val fd = Os.open(folder.path, OsConstants.O_RDONLY, 0)
                try {
                    Os.fsync(fd)
                } finally {
                    Os.close(fd)
                }
            }
        }
        // Our own codes for the core's refusal (it reports the number, as it does an OSStatus on an iPhone).
        internal const val STATUS_READ = -2001L
        internal const val STATUS_WRITE = -2002L
        internal const val STATUS_DAMAGED = -2003L
        internal const val STATUS_KEYSTORE_MISSING = -2004L

    }
}

/** Seals and opens items for [AndroidKeychain]: `seal` gives the nonce followed by the AES-GCM sealed item. */
internal interface ItemSealer {
    fun hasKey(): Boolean

    fun createKey()

    fun seal(name: String, bytes: ByteArray): ByteArray

    fun open(name: String, sealed: ByteArray): ByteArray
}

/** AES-256-GCM with a non-exportable key in the Android Keystore, the item's name as the associated data. */
internal class KeystoreSealer(private val alias: String = AndroidKeychain.ALIAS) : ItemSealer {
    fun aliasMissing(): Boolean =
        !KeyStore.getInstance(KEYSTORE).apply { load(null) }.containsAlias(alias)

    /** Only the copy owner may retire the app key after a confirmed reset. */
    fun delete() {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        if (store.containsAlias(alias)) store.deleteEntry(alias)
        check(aliasMissing())
    }

    @Synchronized
    private fun key(): SecretKey? {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        return store.getKey(alias, null) as SecretKey?
    }

    override fun hasKey(): Boolean = key() != null

    @Synchronized
    override fun createKey() {
        if (key() != null) return
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        generator.generateKey()
    }

    override fun seal(name: String, bytes: ByteArray): ByteArray {
        val secret = key() ?: throw KeychainException.Failed(MISSING)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        // The Keystore picks the nonce, fresh each time.
        cipher.init(Cipher.ENCRYPT_MODE, secret)
        cipher.updateAAD(name.toByteArray())
        return cipher.iv + cipher.doFinal(bytes)
    }

    override fun open(name: String, sealed: ByteArray): ByteArray {
        val secret = key() ?: throw KeychainException.Failed(MISSING)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, secret, GCMParameterSpec(TAG * 8, sealed, 0, NONCE))
        cipher.updateAAD(name.toByteArray())
        return cipher.doFinal(sealed, NONCE, sealed.size - NONCE)
    }

    private companion object {
        const val KEYSTORE = AndroidKeychain.KEYSTORE
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val NONCE = AndroidKeychain.NONCE
        const val TAG = AndroidKeychain.TAG
        const val MISSING = AndroidKeychain.STATUS_KEYSTORE_MISSING
    }
}

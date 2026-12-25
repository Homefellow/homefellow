package org.homefellow.app.core

import java.io.File
import java.nio.file.Files
import java.security.SecureRandom
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import uniffi.homefellow_ffi.KeychainException

/**
 * [AndroidKeychain]'s file handling on the JVM, with a software AES-GCM key standing in for the Android Keystore:
 * writes are atomic and never leave a short item, damaged items fail closed and are never deleted, and two
 * writers never corrupt each other's items.
 */
class AndroidKeychainTest {
    /** The Keystore stand-in: the same layout (nonce, then sealed item with the name as associated data). */
    private class FakeSealer : ItemSealer {
        @Volatile var key: SecretKey? = null
        @Volatile var failSeal = false
        var keysMade = 0

        override fun hasKey() = key != null

        @Synchronized
        override fun createKey() {
            if (key != null) return
            keysMade += 1
            key = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
        }

        override fun seal(name: String, bytes: ByteArray): ByteArray {
            if (failSeal) throw IllegalStateException("keystore busy")
            val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, key!!, GCMParameterSpec(128, nonce))
            cipher.updateAAD(name.toByteArray())
            return nonce + cipher.doFinal(bytes)
        }

        override fun open(name: String, sealed: ByteArray): ByteArray {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key!!, GCMParameterSpec(128, sealed, 0, 12))
            cipher.updateAAD(name.toByteArray())
            return cipher.doFinal(sealed, 12, sealed.size - 12)
        }
    }

    private lateinit var dir: File
    private lateinit var sealer: FakeSealer

    @Before
    fun setUp() {
        dir = Files.createTempDirectory("keys").toFile()
        sealer = FakeSealer()
    }

    @After
    fun tearDown() {
        dir.deleteRecursively()
    }

    private fun keychain() = AndroidKeychain(dir, sealer)

    private fun status(block: () -> Unit): Long {
        try {
            block()
        } catch (e: KeychainException.Failed) {
            return e.status
        }
        fail("expected the keychain to refuse")
        return 0
    }

    private fun scratchFiles() = dir.listFiles()!!.filter { it.name.endsWith(".new") }

    @Test
    fun putThenGetRoundTripsAndLeavesNoScratchFile() {
        val kc = keychain()
        kc.put("identity", ByteArray(80) { it.toByte() })
        assertArrayEquals(ByteArray(80) { it.toByte() }, kc.get("identity"))
        assertNull(kc.get("household-keys"))
        assertEquals(1, sealer.keysMade)
        assertTrue(scratchFiles().isEmpty())
        assertEquals(12 + 80 + 16, File(dir, "identity").length())
    }

    @Test
    fun anEmptyItemIsStillAFullSealedItem() {
        // The core writes an empty key ring when recovering: it must read back, not as damaged.
        val kc = keychain()
        kc.put("household-keys", ByteArray(0))
        assertEquals(12 + 16, File(dir, "household-keys").length())
        assertArrayEquals(ByteArray(0), kc.get("household-keys"))
    }

    @Test
    fun aZeroLengthItemFailsClosedAndIsNeverDeleted() {
        val kc = keychain()
        kc.put("recovery_key", ByteArray(64) { 7 })
        // What a power cut after an unflushed write used to leave behind.
        File(dir, "identity").writeBytes(ByteArray(0))
        File(dir, "household-keys").writeBytes(ByteArray(5))
        assertEquals(-2003L, status { kc.get("identity") })
        assertEquals(-2003L, status { kc.get("household-keys") })
        assertTrue(File(dir, "identity").exists())
        assertTrue(File(dir, "household-keys").exists())
        assertArrayEquals(ByteArray(64) { 7 }, kc.get("recovery_key"))
    }

    @Test
    fun aLeftoverScratchFileFromAnInterruptedWriteIsIgnored() {
        val kc = keychain()
        kc.put("identity", ByteArray(80) { 1 })
        // A write cut off before its rename: the item keeps its previous value.
        File(dir, "identity.123.new").writeBytes(ByteArray(0))
        File(dir, "identity.new").writeBytes(ByteArray(3))
        assertArrayEquals(ByteArray(80) { 1 }, kc.get("identity"))
        kc.put("identity", ByteArray(80) { 2 })
        assertArrayEquals(ByteArray(80) { 2 }, kc.get("identity"))
    }

    @Test
    fun aFailedSealLeavesThePreviousItemWhole() {
        val kc = keychain()
        kc.put("identity", ByteArray(80) { 1 })
        sealer.failSeal = true
        assertEquals(-2002L, status { kc.put("identity", ByteArray(80) { 2 }) })
        sealer.failSeal = false
        assertArrayEquals(ByteArray(80) { 1 }, kc.get("identity"))
        assertTrue(scratchFiles().isEmpty())
    }

    @Test
    fun aFailedRenameCleansUpItsScratchFile() {
        val kc = keychain()
        File(dir, "identity").mkdirs()
        File(File(dir, "identity"), "x").writeText("x")
        assertEquals(-2002L, status { kc.put("identity", ByteArray(80)) })
        assertTrue(scratchFiles().isEmpty())
    }

    @Test
    fun aMissingKeyWithItemsOnDiskRefusesWithoutMintingANewKey() {
        keychain().put("recovery_key", ByteArray(64) { 9 })
        val before = File(dir, "recovery_key").readBytes()
        sealer.key = null
        val kc = keychain()
        assertEquals(-2004L, status { kc.put("identity", ByteArray(80)) })
        assertEquals(-2004L, status { kc.get("recovery_key") })
        assertEquals(1, sealer.keysMade)
        assertArrayEquals(before, File(dir, "recovery_key").readBytes())
        assertFalse(File(dir, "identity").exists())
    }

    @Test
    fun racingWritersAndReadersNeverSeeADamagedItem() {
        // Two keychains on the same folder (as two openers would make), writing the same items while others read.
        val a = keychain()
        val b = keychain()
        a.put("identity", ByteArray(80) { 0 })
        val pool = Executors.newFixedThreadPool(6)
        val start = CountDownLatch(1)
        val failure = AtomicReference<Throwable?>(null)
        val rounds = 200
        repeat(4) { w ->
            val kc = if (w % 2 == 0) a else b
            pool.execute {
                start.await()
                runCatching {
                    repeat(rounds) { i ->
                        kc.put("identity", ByteArray(80) { (w * rounds + i).toByte() })
                        kc.put("household-keys", ByteArray(36 * (i % 3)))
                    }
                }.onFailure { failure.compareAndSet(null, it) }
            }
        }
        repeat(2) { r ->
            val kc = if (r == 0) a else b
            pool.execute {
                start.await()
                runCatching {
                    repeat(rounds * 2) {
                        val id = kc.get("identity")!!
                        assertEquals(80, id.size)
                        assertTrue(id.all { x -> x == id[0] })
                        kc.get("household-keys")?.let { assertEquals(0, it.size % 36) }
                    }
                }.onFailure { failure.compareAndSet(null, it) }
            }
        }
        start.countDown()
        pool.shutdown()
        assertTrue(pool.awaitTermination(60, TimeUnit.SECONDS))
        failure.get()?.let { throw AssertionError("a racing writer or reader failed", it) }
        assertEquals(80, a.get("identity")!!.size)
        assertTrue(scratchFiles().isEmpty())
        assertEquals(1, sealer.keysMade)
    }

    @Test
    fun deleteRemovesTheItem() {
        val kc = keychain()
        kc.put("pending_invite", "code".toByteArray())
        kc.delete("pending_invite")
        kc.delete("pending_invite")
        assertNull(kc.get("pending_invite"))
    }
}

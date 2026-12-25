package org.homefellow.app.core

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.homefellow_ffi.OpenException

class CopyOwnerTest {
    private class Storage : CopyStorage<AutoCloseable> {
        val operations = mutableListOf<String>()
        var damaged = true
        var interrupted = false
        var beforeClear = {}
        var cleared = false
        var alias = true
        var failAt: String? = null
        var thread: Thread? = null

        override fun open(): AutoCloseable {
            thread = Thread.currentThread()
            operations.add("open")
            if (damaged) throw OpenFailure(OpenProblem.Damaged)
            return AutoCloseable {}
        }

        override fun interrupted() = interrupted

        private fun record(name: String) {
            operations.add(name)
            if (failAt == name) error("Interrupted")
        }

        override fun markReset() {
            record("mark")
            interrupted = true
        }

        override fun pauseWork() = record("pause")

        override fun clearLocalCopy() {
            beforeClear()
            record("files")
            cleared = true
            record("keys")
            alias = false
            damaged = false
        }

        override fun finishReset() {
            record("finish")
            interrupted = false
        }
    }

    private suspend fun CopyOwner<AutoCloseable>.failure() =
        runCatching { acquire() }.exceptionOrNull() as OpenFailure

    @Test
    fun localCleanupDoesNotFollowLinksToOtherData() {
        val root = java.nio.file.Files.createTempDirectory("reset-files").toFile().canonicalFile
        val other = root.resolve("independent").apply { mkdir() }
        val file = other.resolve("keep.jpg").apply { writeText("Keep") }
        val reset = root.resolve("household").apply { mkdir() }
        val link = reset.resolve("foreign").toPath()
        try {
            java.nio.file.Files.createSymbolicLink(link, other.toPath())
            assertTrue(runCatching { removeLocalTree(reset) }.isFailure)
            assertEquals("Keep", file.readText())
            java.nio.file.Files.delete(link)
            removeLocalTree(reset)
            assertFalse(reset.exists())
            assertEquals("Keep", file.readText())
        } finally {
            java.nio.file.Files.deleteIfExists(link)
            root.deleteRecursively()
        }
    }

    @Test
    fun ambiguousLockedAndNewerOpensNeverOfferRemoval() {
        for (code in listOf("schema_too_new", "rules_version_lower")) {
            assertEquals(OpenProblem.Update, classifyOpen(OpenException.Failed(code, "keys"), true))
        }
        for (code in listOf("storage", "locked", "unknown", "keys")) {
            assertEquals(OpenProblem.Unavailable, classifyOpen(OpenException.Failed(code, "schema_too_new")))
        }
        assertEquals(OpenProblem.Unavailable, classifyOpen(Exception("keys"), true))
        assertEquals(OpenProblem.Damaged, classifyOpen(OpenException.Failed("damaged_keys", "")))
        assertEquals(OpenProblem.Damaged, classifyOpen(OpenException.Failed("damaged_store", "")))
        assertEquals(OpenProblem.Damaged, classifyOpen(OpenException.Failed("keys", ""), true))
    }

    @Test
    fun openIsOffCallerAndAWorkerOrUnlockInvalidatesTheConfirmation() = runBlocking {
        for (worker in listOf(false, true)) {
            val storage = Storage()
            val owner = CopyOwner(storage)
            val ticket = checkNotNull(owner.failure().permit)
            assertNotEquals(Thread.currentThread(), storage.thread)
            storage.damaged = false
            if (worker) owner.acquire()
            assertTrue(runCatching { owner.reset(ticket) }.isFailure)
            assertSame(owner.current(), owner.acquire())
            assertEquals(listOf("open", "open"), storage.operations)
            assertFalse(storage.cleared)
        }
    }

    @Test
    fun workerCannotWakeDuringRemovalOrReopenWithAStaleConfirmation() = runBlocking {
        val storage = Storage()
        val owner = CopyOwner(storage)
        val ticket = checkNotNull(owner.failure().permit)
        val paused = CountDownLatch(1)
        val finish = CountDownLatch(1)
        storage.beforeClear = {
            paused.countDown()
            check(finish.await(5, TimeUnit.SECONDS))
        }
        val reset = async(Dispatchers.Default) { owner.reset(ticket) }
        try {
            assertTrue(paused.await(5, TimeUnit.SECONDS))
            assertNull(owner.failure().permit)
            assertNull(owner.current())
        } finally {
            finish.countDown()
        }
        reset.await()
        assertEquals(listOf("open", "open", "mark", "pause", "files", "keys", "finish"), storage.operations)
        assertTrue(runCatching { owner.reset(ticket) }.isFailure)
        val fresh = owner.acquire()
        assertSame(fresh, owner.acquire())
    }

    @Test
    fun restartRequiresExplicitCompletionAfterEachFailedStep() = runBlocking {
        for (step in listOf("mark", "pause", "files", "keys", "finish")) {
            val storage = Storage().apply { failAt = step }
            val owner = CopyOwner(storage)
            val ticket = checkNotNull(owner.failure().permit)
            assertTrue(runCatching { owner.reset(ticket) }.isFailure)
            assertEquals(step != "mark", storage.interrupted)
            assertEquals(step == "keys" || step == "finish", storage.cleared)
            assertEquals(step != "finish", storage.alias)
            val restart = CopyOwner(storage)
            assertTrue(runCatching { restart.reset(ticket) }.isFailure)
            val resume = checkNotNull(restart.failure().permit)
            assertEquals(step != "mark", resume.interrupted)
            storage.failAt = null
            restart.reset(resume)
            assertFalse(storage.alias)
            assertTrue(storage.cleared)
            assertFalse(storage.interrupted)
            assertSame(restart.acquire(), restart.current())
        }
    }
}

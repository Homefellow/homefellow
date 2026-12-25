package org.homefellow.app.settings

import org.homefellow.app.core.FileReceipt
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.nio.file.Files
import kotlinx.coroutines.runBlocking
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class RecoveryRequestsTest {
    private val file = File("Riveras.hfbackup")

    @Test fun anAbsentOrInvalidCountIsNeverALoadWithZeroChanges() {
        val request = RecoveryRequests.load(file)
        assertEquals(CoreOperation.LoadBackup, request.operation)
        assertEquals(mapOf("path" to file.absolutePath), request.fields)
        val reply = JSONObject().put("position", 17)
        assertThrows(CoreRefusal::class.java) { request.decode(reply) }
        for (bad in listOf(JSONObject.NULL, "0", 0.1, -1, false)) {
            assertThrows(CoreRefusal::class.java) { request.decode(reply.put("added", bad)) }
        }
        assertEquals(0L, request.decode(reply.put("added", 0)))
        val attached = RecoveryRequests.loadAfterRecovery(file, "example")
        assertEquals("example", attached.fields["words"])
        assertEquals(2L, attached.decode(reply.put("added", 2)))
    }

    @Test fun refuseMalformedHeadersBeforeLoadingAndRequireConfirmationOfTheChosenPath() {
        val inspect = RecoveryRequests.inspect(file)
        val header = JSONObject("""{"made_by":"d","made_at":"2026-11-23","position":6,"maker_belongs":true,"this_household":true}""")
        assertNull(BackupCheck.refusal(inspect.decode(header)))
        for (key in listOf("this_household", "maker_belongs", "current_key")) {
            for (bad in listOf(JSONObject.NULL, "true", 1)) {
                val wrong = JSONObject(header.toString()).put(key, bad)
                assertThrows(CoreRefusal::class.java) { inspect.decode(wrong) }
            }
        }
        val write = RecoveryRequests.write(file)
        val reply = JSONObject().put("length", 5).put("path", "another")
        assertThrows(CoreRefusal::class.java) { write.decode(reply) }
        write.decode(reply.put("path", file.absolutePath))
        for (bad in listOf(JSONObject.NULL, 7, "short", "z".repeat(64))) {
            assertThrows(CoreRefusal::class.java) { write.decode(reply.put("sha256", bad)) }
        }
        assertEquals(5L, write.decode(reply.put("sha256", "e".repeat(64))).length)
    }

    @Test fun sharedBackupReceiptIncludesLegacyAndCorruptRanges() {
        val text = requireNotNull(javaClass.getResourceAsStream("/backup.json")).bufferedReader().use { it.readText() }
        val cases = JSONObject(text)
        val reply = cases.getJSONObject("native").put("path", file.absolutePath)
        val call = RecoveryRequests.write(file)
        val made = call.decode(reply)
        assertTrue(made.ready)
        assertEquals(BackupVersion(24, 5, 3), made.version)
        val coverage = reply.getJSONObject("coverage")
        for (key in listOf("position", "records", "sha256")) {
            val broken = JSONObject(reply.toString()).apply { remove(key) }
            assertThrows(CoreRefusal::class.java) { call.decode(broken) }
        }
        reply.remove("coverage")
        assertFalse(call.decode(reply).ready)
        assertThrows(CoreRefusal::class.java) { call.decode(reply.put("coverage", JSONObject.NULL)) }
        val partial = cases.getJSONObject("partial")
        partial.keys().forEach { coverage.put(it, partial.get(it)) }
        reply.put("coverage", coverage)
        assertFalse(call.decode(reply).ready)
        val bad = cases.getJSONArray("bad_gaps")
        for (i in 0 until bad.length()) {
            coverage.put("gaps", bad.get(i))
            assertThrows(CoreRefusal::class.java) { call.decode(reply) }
        }
    }

    @Test fun onlyAVerifiedCopyAdvancesAnAutomaticGeneration() {
        val request = RecoveryRequests.write(file)
        val reply = JSONObject().put("path", file.absolutePath).put("length", 6)
            .put("sha256", "e".repeat(64)).put("position", 24).put("records", 5)
        assertFalse(request.decode(reply).ready)
        val fields = JSONObject("""{"complete":true,"unconfirmed":0,"omitted":0,"gaps":[],"waiting_for_copy":false,
            "list_version":5,"key_number":3,"recovery_signed":true,"current_key":true,"maker_belongs":true,
            "refresh":false,"photos":false,"device_data":false}""")
        val made = request.decode(reply.put("coverage", fields))
        assertTrue(made.ready)
        val version = requireNotNull(made.version)
        assertTrue(version.follows(BackupVersion(24, 5, 3)))
        assertFalse(version.follows(BackupVersion(25, 5, 3)))
        assertFalse(version.follows(BackupVersion(24, 6, 3)))
        assertFalse(version.follows(BackupVersion(24, 5, 4)))
        for ((key, value) in listOf(
            "gaps" to org.json.JSONArray("[[3,5]]"), "waiting_for_copy" to true, "unconfirmed" to 1,
            "omitted" to 2, "current_key" to false, "maker_belongs" to false, "refresh" to true,
            "complete" to false, "photos" to true, "device_data" to true,
        )) {
            assertFalse(request.decode(reply.put("coverage", JSONObject(fields.toString()).put(key, value))).ready)
        }
        for (bad in listOf("[]", JSONObject.NULL, org.json.JSONArray("[[8,7]]"), org.json.JSONArray("[[1,false]]"))) {
            assertThrows(CoreRefusal::class.java) { request.decode(reply.put("coverage", fields.put("gaps", bad))) }
        }
        val temp = File.createTempFile("riveras", ".hfbackup")
        try {
            temp.writeText("123456")
            assertNull(made.receipt(temp))
        } finally {
            temp.delete()
        }
    }

    @Test fun aReceiptChecksEveryByteBeforeReplacingAnOlderBackup() {
        val original = "Riveras".toByteArray()
        val receipt = requireNotNull(FileReceipt.read(original.inputStream()))
        assertEquals(original.size.toLong(), receipt.length)
        assertTrue(receipt.matches(original.inputStream()))
        assertFalse(receipt.matches(original.copyOf(original.size - 1).inputStream()))
        assertFalse(receipt.matches((original + 1.toByte()).inputStream()))
        assertFalse(receipt.matches("riveras".byteInputStream()))
    }

    @Test fun onlyTwentyFourWordsMayBeShownAndARefusalContainsNoWords() {
        assertNull(RecoveryRequests.kept.decode(JSONObject().put("words", JSONObject.NULL)))
        assertThrows(CoreRefusal::class.java) { RecoveryRequests.kept.decode(JSONObject()) }
        val sample = List(24) { "example$it" }
        val reply = JSONObject().put("words", sample.joinToString("  "))
        assertEquals(sample, RecoveryRequests.kept.decode(reply))
        assertEquals(sample, RecoveryRequests.make.decode(reply))
        assertEquals(true, RecoveryRequests.make.fields["keep"])
        val error = assertThrows(CoreRefusal::class.java) { RecoveryRequests.make.decode(reply.put("words", "example")) }
        assertEquals(RefusalCode.Unreadable.wire, error.code)
        assertFalse(error.message.orEmpty().contains("example"))
        assertThrows(CoreRefusal::class.java) { RecoveryRequests.shown.decode(JSONObject().put("shown", "true")) }
    }

    @Test fun partialImportsAreDiscardedAndACopyBelongsOnlyToItsPicker() {
        val directory = Files.createTempDirectory("backups").toFile()
        try {
            assertThrows(IOException::class.java) {
                runBlocking {
                    IncomingBackup.copy(directory) {
                        object : InputStream() {
                            private var first = true
                            override fun read(): Int = if (first) { first = false; 1 } else throw IOException()
                        }
                    }
                }
            }
            assertTrue(directory.listFiles()!!.isEmpty())
            val selected = runBlocking { IncomingBackup.copy(directory) { "test".byteInputStream() } }
            val other = runBlocking { IncomingBackup.copy(directory) { "other".byteInputStream() } }
            other.delete()
            assertEquals("test", selected.readText())
        } finally {
            directory.deleteRecursively()
        }
    }
}

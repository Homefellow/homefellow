package org.homefellow.app.setup

import org.homefellow.app.settings.BackupCheck
import org.homefellow.app.settings.RecoveryRequests
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Row 212: a backup's header is read first, and one that can't be loaded is said, not loaded. */
class BackupCheckTest {
    private fun header(thisHousehold: Boolean = true, makerBelongs: Boolean = true, currentKey: Boolean? = true) =
        RecoveryRequests.inspect(java.io.File("example.hfbackup")).decode(
            JSONObject("""{"made_by":"d1","made_at":"2026-11-28T15:15:00Z","position":12,"maker_belongs":$makerBelongs,"this_household":$thisHousehold,"recovery_signed":true}""")
                .apply { if (currentKey != null) put("current_key", currentKey) },
        )

    @Test
    fun aBackupFromBeforeTheWordsChangedIsSaidBeforeLoading() {
        assertEquals("This backup is from before the recovery words changed.", BackupCheck.refusal(header(currentKey = false)))
        assertNull(BackupCheck.refusal(header()))
        // An older core without the field: loadable, the core's own refusal still guards it.
        assertNull(BackupCheck.refusal(header(currentKey = null)))
        // Another household's is said as that, whatever its key.
        assertEquals("This backup is of another household.", BackupCheck.refusal(header(thisHousehold = false, currentKey = false)))
        assertTrue(BackupCheck.refusal(header(makerBelongs = false))!!.startsWith("The phone that made this backup has been removed"))
        assertEquals("That isn't a Homefellow backup.", BackupCheck.refusal(null))
    }
}

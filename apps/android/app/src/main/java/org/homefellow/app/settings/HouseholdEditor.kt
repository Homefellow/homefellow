package org.homefellow.app.settings

import kotlinx.coroutines.CancellationException
import org.homefellow.app.core.CoreAction
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.words
import org.homefellow.app.home.HomeRequests
import org.homefellow.app.home.HouseholdChange

internal fun CoreRefusal.savingWords(): String? = words(CoreAction.Saving)

/** Keep one delivery per editor and device access. A refusal ends it. A
 * missing or unrelated reply leaves the same request available on retry. */
internal class HouseholdEditor(private val write: suspend (CoreSave<SavedRow>) -> SavedRow) {
    private var pending: CoreSave<SavedRow>? = null
    private var saving = false

    suspend fun save(change: HouseholdChange, failed: (String) -> Unit): Boolean {
        if (saving) return false
        val request = pending?.takeIf { it.fields["change"] == change.fields() }
            ?: HomeRequests.setHousehold(change)
        pending = request
        saving = true
        return try {
            write(request)
            pending = null
            true
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            if (error is CoreRefusal && error.refusalCode != RefusalCode.Unreadable) pending = null
            failed((error as? CoreRefusal)?.savingWords() ?: SettingsWords.DIDNT_WORK)
            false
        } finally {
            saving = false
        }
    }
}

package org.homefellow.app.family

import org.homefellow.app.core.Core
import org.homefellow.app.core.flagField
import org.homefellow.app.core.save
import org.homefellow.app.core.textField
import org.homefellow.app.core.unreadable
import org.json.JSONObject

internal data class Undone(val entry: String, val undoes: String) {
    companion object {
        fun decode(reply: JSONObject, expected: String): Undone {
            if (!reply.flagField("ok")) unreadable("ok")
            val entry = reply.textField("entry")
            val undoes = reply.textField("undoes")
            if (undoes != expected || entry == undoes) unreadable("undoes")
            return Undone(entry, undoes)
        }
    }
}

internal suspend fun Core.undo(entry: String): Undone = save(FamilyRequests.undo(entry))

/** A personal tablet on the wall still saves under its owner. Both paths
 * go through the core's short-lived visible-action check. */
internal suspend fun Core.undoOnBoard(entry: String, shared: Boolean) {
    if (shared) save(FamilyRequests.undoOnScreen(entry)) else undo(entry)
}

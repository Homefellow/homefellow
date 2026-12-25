package org.homefellow.app.app

import org.homefellow.app.setup.SetupWords

/** The shell's own sentences, the iPhone's words. */
object ShellWords {
    /** An invite link tapped by someone already in the household: "You're already in the Riveras." */
    fun alreadyIn(household: String?): String {
        val h = household?.trim().orEmpty()
        return if (h.isEmpty()) "You're already in this household." else "You're already in ${SetupWords.midSentence(h)}."
    }
}

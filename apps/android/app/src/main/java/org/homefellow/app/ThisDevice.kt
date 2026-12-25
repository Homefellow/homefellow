package org.homefellow.app

import android.content.res.Resources

/**
 * What to call the thing in the person's hand (docs/app.md, "The words": say phone, never device): "phone", or
 * "tablet" on a screen 600 dp or more across its shorter side. The iPhone app says "this iPhone" or "this iPad" the
 * same way.
 */
object ThisDevice {
    const val PHONE = "phone"
    const val TABLET = "tablet"

    /** "phone" or "tablet", lower case, for the middle of a sentence: "Chats stay on this phone." */
    val word: String by lazy {
        runCatching {
            if (Resources.getSystem().configuration.smallestScreenWidthDp >= 600) TABLET else PHONE
        }.getOrDefault(PHONE)
    }
}

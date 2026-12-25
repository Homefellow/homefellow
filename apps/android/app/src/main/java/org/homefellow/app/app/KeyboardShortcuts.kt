package org.homefellow.app.app

import android.view.KeyEvent
import android.view.KeyboardShortcutGroup
import android.view.KeyboardShortcutInfo
import org.homefellow.app.AppTab

/**
 * A hardware keyboard on a tablet (or a phone): Ctrl+1 to Ctrl+5 for the places in the bar's order, Ctrl+, for
 * Settings and Ctrl+F for search, as the Mac's ⌘1… and ⌘, (docs/app.md, "On a Mac"). Android lists them itself
 * under Meta+/ (the keyboard shortcuts helper).
 */
object KeyboardShortcuts {
    sealed interface Action {
        data class Go(val tab: AppTab) : Action
        data object Settings : Action
        data object Search : Action
    }

    /** What a key pressed with Ctrl does, or null for nothing. */
    fun action(keyCode: Int, ctrl: Boolean): Action? {
        if (!ctrl) return null
        val places = AppTab.entries
        val n = when (keyCode) {
            KeyEvent.KEYCODE_1 -> 0
            KeyEvent.KEYCODE_2 -> 1
            KeyEvent.KEYCODE_3 -> 2
            KeyEvent.KEYCODE_4 -> 3
            KeyEvent.KEYCODE_5 -> 4
            else -> -1
        }
        if (n >= 0) return places.getOrNull(n)?.let { Action.Go(it) }
        return when (keyCode) {
            KeyEvent.KEYCODE_COMMA -> Action.Settings
            KeyEvent.KEYCODE_F -> Action.Search
            else -> null
        }
    }

    /** The group Android's shortcuts helper shows (Android 7 and later, where it's asked for). */
    @androidx.annotation.RequiresApi(24)
    fun group(): KeyboardShortcutGroup {
        val keys = listOf(KeyEvent.KEYCODE_1, KeyEvent.KEYCODE_2, KeyEvent.KEYCODE_3, KeyEvent.KEYCODE_4, KeyEvent.KEYCODE_5)
        val items = AppTab.entries.mapIndexed { i, tab ->
            KeyboardShortcutInfo(tab.label, keys[i], KeyEvent.META_CTRL_ON)
        } + listOf(
            KeyboardShortcutInfo("Search", KeyEvent.KEYCODE_F, KeyEvent.META_CTRL_ON),
            KeyboardShortcutInfo("Settings", KeyEvent.KEYCODE_COMMA, KeyEvent.META_CTRL_ON),
        )
        return KeyboardShortcutGroup("Homefellow", items)
    }
}

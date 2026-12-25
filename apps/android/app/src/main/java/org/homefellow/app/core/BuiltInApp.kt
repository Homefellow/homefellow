// Generated from crates/core/src/apps.rs by scripts/contracts/apps.py --write.
package org.homefellow.app.core

enum class BuiltInApp(val key: String, val title: String, val detail: String) {
    Lists("lists", "Lists", "Groceries and shared lists"),
    Chores("chores", "Chores", "Chore charts, stars and rewards"),
    Contacts("contacts", "Address book", "Contacts and holiday cards"),
    Photos("photos", "Photos", "Shared photos and family frames");

    companion object {
        fun from(key: String?): BuiltInApp? = entries.find { it.key == key }
    }
}

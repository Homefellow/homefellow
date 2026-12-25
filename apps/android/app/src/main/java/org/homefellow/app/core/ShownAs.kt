package org.homefellow.app.core

/** How a calendar is shown to the household. */
enum class ShownAs(val wireValue: String, val label: String) {
    Everything("everything", "Everything"),
    BusyOnly("busy_only", "Busy only"),
    Off("off", "Off");

    companion object {
        fun fromWire(value: String): ShownAs =
            entries.firstOrNull { it.wireValue == value } ?: unreadable("shown_as")

        /** No old preference means the default. A damaged choice cannot opt into sending details. */
        fun stored(value: String?): ShownAs = when (value) {
            null -> Everything
            else -> entries.firstOrNull { it.wireValue == value } ?: Off
        }
    }
}

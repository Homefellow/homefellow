// Generated from assets/design/tokens.json by scripts/contracts/design.py --write.
package org.homefellow.app.screen

enum class PersonColour(val light: Long, val dark: Long) {
    Teal(0xFF23897D, 0xFF4FC0B2),
    Violet(0xFF7E55CC, 0xFFA88BE6),
    Orange(0xFFD96A28, 0xFFF09A5E),
    Blue(0xFF2F6FD6, 0xFF6FA0F0),
    Rose(0xFFC9446F, 0xFFE7799B),
    Brown(0xFF9A6634, 0xFFC99A6A),
    Green(0xFF3F8A3A, 0xFF79C273),
    Plum(0xFF8E3B78, 0xFFC679B0),
    Red(0xFFB8483B, 0xFFE58A7E),
    Slate(0xFF5B6B82, 0xFF9AA8BC);

    companion object {
        fun named(word: String?, n: Int): PersonColour =
            entries.firstOrNull { it.name.equals(word, ignoreCase = true) } ?: entries[n % entries.size]
    }
}

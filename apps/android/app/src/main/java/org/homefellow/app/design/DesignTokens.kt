// Generated from assets/design/tokens.json by scripts/contracts/design.py --write.
package org.homefellow.app.design

internal object DesignTokens {
    class Tone(val light: Long, val dark: Long) {
        operator fun invoke(isDark: Boolean) = if (isDark) dark else light
    }
    val ink = Tone(0xFF14203A, 0xFFFFF6E5)
    val ink2 = Tone(0xFF5A6275, 0xADFFF6E5)
    val ink3 = Tone(0xFF8C92A1, 0x73FFF6E5)
    val hairline = Tone(0x2114203A, 0x24FFF6E5)
    val sheet = Tone(0xFFFFFDF7, 0xFF14203A)
    val paper = Tone(0xFFF5F0E4, 0xFF10173A)
    val row = Tone(0xFFFFFFFF, 0xFF1C2A4A)
    val sun = Tone(0xFFFFD766, 0xFFFFD766)
    val sunPale = Tone(0xFFFFF1C2, 0xFF3D3620)
    val gold = Tone(0xFFC99700, 0xFFE0B42A)
    val error = Tone(0xFFA8322A, 0xFFF08A80)
    val night = Tone(0xFF1A2150, 0xFF1A2150)
    val cream = Tone(0xFFFFF6E5, 0xFFFFF6E5)
    val fills = listOf(0xFFF7D9BF, 0xFFD3E3C8, 0xFFCADCF0, 0xFFDED6F0, 0xFFF2D3DA, 0xFFEBDDC4)
}

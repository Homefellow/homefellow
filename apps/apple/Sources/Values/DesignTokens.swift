// Generated from assets/design/tokens.json by scripts/contracts/design.py --write.
enum DesignTokens {
    struct Tone: Sendable {
        let light, dark: UInt32
        let lightOpacity, darkOpacity: Double
    }
    static let ink = Tone(light: 0x14203A, dark: 0xFFF6E5, lightOpacity: 1, darkOpacity: 1)
    static let ink2 = Tone(light: 0x5A6275, dark: 0xFFF6E5, lightOpacity: 1, darkOpacity: 0.68)
    static let ink3 = Tone(light: 0x8C92A1, dark: 0xFFF6E5, lightOpacity: 1, darkOpacity: 0.45)
    static let hairline = Tone(light: 0x14203A, dark: 0xFFF6E5, lightOpacity: 0.13, darkOpacity: 0.14)
    static let sheet = Tone(light: 0xFFFDF7, dark: 0x14203A, lightOpacity: 1, darkOpacity: 1)
    static let paper = Tone(light: 0xF5F0E4, dark: 0x10173A, lightOpacity: 1, darkOpacity: 1)
    static let row = Tone(light: 0xFFFFFF, dark: 0x1C2A4A, lightOpacity: 1, darkOpacity: 1)
    static let sun = Tone(light: 0xFFD766, dark: 0xFFD766, lightOpacity: 1, darkOpacity: 1)
    static let sunPale = Tone(light: 0xFFF1C2, dark: 0x3D3620, lightOpacity: 1, darkOpacity: 1)
    static let gold = Tone(light: 0xC99700, dark: 0xE0B42A, lightOpacity: 1, darkOpacity: 1)
    static let error = Tone(light: 0xA8322A, dark: 0xF08A80, lightOpacity: 1, darkOpacity: 1)
    static let night = Tone(light: 0x1A2150, dark: 0x1A2150, lightOpacity: 1, darkOpacity: 1)
    static let cream = Tone(light: 0xFFF6E5, dark: 0xFFF6E5, lightOpacity: 1, darkOpacity: 1)
    static let fills: [UInt32] = [0xF7D9BF, 0xD3E3C8, 0xCADCF0, 0xDED6F0, 0xF2D3DA, 0xEBDDC4]
    static let people: [String: Tone] = [
        "teal": Tone(light: 0x23897D, dark: 0x4FC0B2, lightOpacity: 1, darkOpacity: 1),
        "violet": Tone(light: 0x7E55CC, dark: 0xA88BE6, lightOpacity: 1, darkOpacity: 1),
        "orange": Tone(light: 0xD96A28, dark: 0xF09A5E, lightOpacity: 1, darkOpacity: 1),
        "blue": Tone(light: 0x2F6FD6, dark: 0x6FA0F0, lightOpacity: 1, darkOpacity: 1),
        "rose": Tone(light: 0xC9446F, dark: 0xE7799B, lightOpacity: 1, darkOpacity: 1),
        "brown": Tone(light: 0x9A6634, dark: 0xC99A6A, lightOpacity: 1, darkOpacity: 1),
        "green": Tone(light: 0x3F8A3A, dark: 0x79C273, lightOpacity: 1, darkOpacity: 1),
        "plum": Tone(light: 0x8E3B78, dark: 0xC679B0, lightOpacity: 1, darkOpacity: 1),
        "red": Tone(light: 0xB8483B, dark: 0xE58A7E, lightOpacity: 1, darkOpacity: 1),
        "slate": Tone(light: 0x5B6B82, dark: 0x9AA8BC, lightOpacity: 1, darkOpacity: 1),
    ]
}

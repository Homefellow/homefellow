"""Check key-to-platform wiring independently from the generated values."""
import json
from pathlib import Path
import unittest

import design


class Design(unittest.TestCase):
    def setUp(self):
        self.tokens = json.loads(Path(design.SOURCE).read_text())

    def test_native_colours(self):
        for path, function, constructor in (
            ("apps/ios/Design/Palette.swift", "dynamic", "hex"),
            ("apps/macos/Design/MacPalette.swift", "adaptive", "rgb"),
        ):
            text = Path(path).read_text()
            for key in self.tokens["colour"]:
                label = "sunColour" if key == "sun" and constructor == "hex" else key
                value = (f"Color({constructor}: DesignTokens.{key}.light)" if key in ("night", "sun", "cream")
                         else f"{function}(DesignTokens.{key})")
                self.assertIn(f"static let {label} = {value}\n", text, path)
            self.assertIn(f"static let fixedInk = Color({constructor}: DesignTokens.ink.light)", text)
            self.assertIn("static let fills: [Color] = DesignTokens.fills.map", text)
            self.assertIn("let tone = DesignTokens.people[word]", text)
            self.assertIn(f"return {function}(tone)", text)
            self.assertIn(f"{function}(light: tone.light, lightOpacity: tone.lightOpacity, "
                          "dark: tone.dark, darkOpacity: tone.darkOpacity)", text)

        app = Path(design.ANDROID + "design/AppDesign.kt").read_text()
        board = Path(design.ANDROID + "screen/ScreenLook.kt").read_text()
        names = {"hairline": "Line", "row": "White", "paper": "Cream", "cream": "SkyCream"}
        for key in self.tokens["colour"]:
            label = names.get(key, key[0].upper() + key[1:])
            if key in ("sun", "night", "cream"):
                self.assertIn(f"val {label}: Color = Color(DesignTokens.{key}.light)", app)
                self.assertIn(f"val {key} = Color(DesignTokens.{key}.light)", board)
            else:
                self.assertIn(f"val {label}: Color get() = Color(DesignTokens.{key}(isDark))", app)
                if key != "row":
                    self.assertIn(f"fun {key}() = Color(DesignTokens.{key}(LocalDark.current))", board)
        for path in (app, board):
            self.assertIn("DesignTokens.fills.map", path)
            self.assertIn("DesignTokens.ink.light", path)

    def test_swift_pairs_pinned_by_palette_parity(self):
        # Moved from Android's PaletteParityTest. Bind the expected pair
        # to its key as well as checking the literal values.
        values = Path("apps/apple/Sources/Values/DesignTokens.swift").read_text()
        for name, light, dark in (
            ("ink", "14203A", "FFF6E5"),
            ("sheet", "FFFDF7", "14203A"),
            ("paper", "F5F0E4", "10173A"),
            ("row", "FFFFFF", "1C2A4A"),
            ("sunPale", "FFF1C2", "3D3620"),
            ("gold", "C99700", "E0B42A"),
            ("error", "A8322A", "F08A80"),
        ):
            self.assertIn(f"let {name} = Tone(light: 0x{light}, dark: 0x{dark},", values)

    def test_browser_palette(self):
        css = Path("apps/web/ui/style.css").read_text()
        self.assertTrue(css.startswith("@import './designTokens.css';"))
        for token in ("ink", "sub", "hint", "row", "sun", "hair", "gold", "paper"):
            self.assertNotIn(f"--{token}:", css.split("button,")[0])
        self.assertIn("tokens.person[", Path("apps/web/ui/faces.tsx").read_text())
        self.assertIn("tokens.fills[", Path("apps/web/ui/faces.tsx").read_text())

    def test_scale_and_round_opacity_exactly_once(self):
        self.tokens["colour"]["ink2"] = {"light": "#19283C", "dark": "#FAB06F", "darkOpacity": .5}
        outputs = dict(design.outputs(self.tokens))
        self.assertEqual(len(outputs), 4)
        self.assertIn("ink2 = Tone(light: 0x19283C, dark: 0xFAB06F, lightOpacity: 1, darkOpacity: 0.5)",
                      outputs["apps/apple/Sources/Values/DesignTokens.swift"])
        self.assertIn("ink2 = Tone(0xFF19283C, 0x80FAB06F)", outputs[design.ANDROID + "design/DesignTokens.kt"])
        self.assertIn("--sub: light-dark(#19283c, #fab06f80);", outputs["apps/web/ui/designTokens.css"])
        self.assertEqual(outputs, dict(design.outputs(self.tokens)))

    def test_reject_non_colours(self):
        for section, name, key, value in [
            ("colour", "row", "light", "#1234"),
            ("person", "teal", "lightOpacity", .5),
            ("colour", "ink2", "darkOpacity", 1.01),
            ("colour", "night", "dark", "#ABABAB"),
        ]:
            tokens = json.loads(Path(design.SOURCE).read_text())
            tokens[section][name][key] = value
            with self.assertRaises(ValueError):
                list(design.outputs(tokens))

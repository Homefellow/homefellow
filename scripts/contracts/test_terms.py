"""The same phrase must be safe to render verbatim in all three languages."""
import unittest

import terms


class ListLabels(unittest.TestCase):
    def test_invalid_forms(self):
        for forms in [
            {}, [], {"one": "{count}"}, {"other": None}, {"other": ""},
            {"other": "many"}, {"other": "{count} {count}"},
            {"other": "{count}", "two": "{count}"},
            {"other": "{count}", "zero": "{count}"},
            *({"other": "{count}" + c} for c in ['"', "$", "`", "{", "}", "\n", "\t", "\\"]),
        ]:
            with self.subTest(forms=forms), self.assertRaises(ValueError):
                list(terms.variants("toGet", forms))

    def test_exact_zero_wins(self):
        self.assertEqual(
            list(terms.variants("toGet", {"other": "{count} to get", "zero": "Nothing to get"})),
            [(0, "Nothing to get"), (None, "{count} to get")],
        )

"""Rejected appliance picker inputs must fail before native generation."""

import json
import unittest

from household import CARE, ROOT, check_care, unique


class ApplianceCare(unittest.TestCase):
    def setUp(self):
        self.care = json.loads((ROOT / CARE).read_text(), object_pairs_hook=unique)

    def test_offset_must_fit_the_repeat_interval(self):
        for offset in (0, 2, True, "1"):
            with self.subTest(offset=offset), self.assertRaises(ValueError):
                self.care["firstMonths"]["oneToThree"][0] = offset
                check_care(self.care)

    def test_room_groups_cannot_overrule_one_another(self):
        rooms = self.care["places"]
        rooms[0]["kinds"].append(rooms[1]["kinds"][0])
        with self.assertRaises(ValueError):
            check_care(self.care)

    def test_picker_needs_distinct_choices(self):
        self.care["filterSizes"] *= 2
        with self.assertRaises(ValueError):
            check_care(self.care)

    def test_every_repeat_interval_has_an_entry(self):
        self.care["firstMonths"]["thisYear"].pop()
        with self.assertRaises(ValueError):
            check_care(self.care)

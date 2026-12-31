# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

"""Run with REGISTERS pointing at the extracted checklist archive."""
import os
import unittest
from pathlib import Path
from unittest.mock import patch

from catalog import RETIRED, build, by_id, catalog, read_table, verify


class Catalog(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.registers = Path(os.environ["REGISTERS"])
        cls.directory = Path(os.environ["EVIDENCE"])
        cls.results = verify(cls.directory)
        cls.data = catalog(cls.registers, cls.results["pins"])
        cls.rows = cls.data["checks"]

    def test_active(self):
        self.assertEqual(len(self.rows), 662)
        self.assertEqual(set(self.data["retired"]), RETIRED)
        self.assertTrue(RETIRED.isdisjoint(self.rows))
        self.assertEqual(sum("pin" in r for r in self.rows.values()), 597)
        self.assertEqual(len({r["input"]["id"] for r in self.rows.values()}), 662)
        self.assertIn(self.results["pins"]["pro"], self.rows["TM013"]["pin"]["url"])
        self.assertIn(self.results["pins"]["desktop"], self.rows["OS001"]["pin"]["url"])
        self.assertNotIn("pin", self.rows["B005"])

    def test_owners(self):
        self.assertEqual(sum(len(r["props"]) for r in self.rows.values()), 836)
        self.assertEqual(sum(len(r["elements"]) for r in self.rows.values()), 7799)
        self.assertIn("X001", self.rows["C040"]["children"])
        self.assertIn("SL019", self.rows["C069"]["children"])
        self.assertIn("F032", self.rows["C157"]["children"])
        self.assertEqual(self.rows["SL019"]["site"]["tag"], "slot")
        self.assertEqual(sum("site" in r for r in self.rows.values()), 94)
        self.assertIn("C125", self.rows["V005"]["usedBy"])
        self.assertTrue(any(r["path"] == "/" for r in self.rows["V028"]["routes"]))
        self.assertFalse(any(r["path"] == "/" for r in self.rows["V028"]["pinnedRoutes"]))
        self.assertTrue(self.rows["V019"]["routes"])

    def test_dispatch(self):
        self.assertEqual(len(self.rows["DY018"]["providers"]), 20)
        self.assertIn("DY018", self.rows["A022"]["supplies"])
        self.assertEqual(self.rows["DY030"]["providers"], ["TM012", "WH006"])
        self.assertEqual(self.rows["DY019"]["providers"], ["ORG002", "B002"])
        self.assertEqual(self.rows["DY036"]["providers"], ["C030", "B005"])
        self.assertEqual(self.rows["DY023"]["providers"], [])

    def test_invalid_registers(self):
        with self.assertRaises(ValueError):
            by_id([{"id": "V001"}] * 2)
        with patch("catalog.read_table", return_value=[{"id": "C004"}]):
            with self.assertRaisesRegex(ValueError, "Retired"):
                catalog(self.registers, self.results["pins"])

        def corrupt(path):
            rows = read_table(path)
            if path.name == "elements.csv":
                rows[0]["fixture"] = "wrong"
            return rows

        with patch("catalog.read_table", corrupt), self.assertRaisesRegex(ValueError, "owner"):
            catalog(self.registers, self.results["pins"])

    def test_no_preview_credit(self):
        with patch.dict(self.results["cases"][0], {"ids": ["B005"]}), patch(
                "catalog.verify", return_value=self.results), self.assertRaisesRegex(
                    ValueError, "No pinned fixture"):
            build(self.registers, self.directory)

    def test_paired_owners(self):
        cases = self.results["cases"]
        self.assertEqual(len({case["key"] for case in cases}), 48)
        for state, expected in [
            ("form", {"F001", "F004", "F006", "F007", "C046", "SL010", "SL011"}),
            ("chat", {"F002", "F004", "F006", "F007", "C046", "SL010", "SL011"}),
            ("compact", {"F003", "F004", "F006", "F007", "C046", "SL010", "SL011"}),
            ("readonly", {"F001", "F004", "F005", "F006", "F007", "C046", "SL010", "SL011"}),
            ("horizontal", {"A009", "A014", "DY018"}),
            ("vertical", {"A009", "A014", "DY018"}),
            ("off", {"C125", "F020", "F021"}),
            ("on", {"C125", "F020", "F021"}),
        ]:
            group = [c for c in cases if c["sample"]["state"] == state]
            self.assertEqual(len(group), 6)
            self.assertEqual({(c["sample"]["theme"], c["sample"]["scale"]) for c in group},
                             {(t, s) for t in ("dark", "light") for s in (1, 1.5, 2)})
            for case in group:
                self.assertEqual(set(case["ids"]), expected)
                self.assertIn(case["sample"]["specimen"], expected)

    def test_pinned_providers(self):
        profiles = {c["sample"]["state"]: c["resolved"] for c in self.results["providerCases"]}
        self.assertEqual(set(profiles), {"admin", "member", "none", "sharing", "webhooks"})
        self.assertEqual(profiles["admin"]["DY019"][1]["id"], "B002")
        self.assertEqual([p["id"] for p in profiles["member"]["DY019"]], ["ORG002"])
        self.assertFalse(any(profiles["none"].values()))
        self.assertEqual(profiles["sharing"]["DY030"][0]["id"], "TM012")
        self.assertEqual(profiles["webhooks"]["DY030"][0]["id"], "WH006")
        with patch.dict(profiles["admin"]["DY019"][0], {"id": "B005"}), patch(
                "catalog.verify", return_value=self.results), self.assertRaisesRegex(
                    ValueError, "Unexpected pinned provider"):
            build(self.registers, self.directory)

    def test_evidence(self):
        self.assertEqual(len(self.results["cases"]), 48)
        for case in self.results["cases"]:
            self.assertEqual(case["width"], case["sample"]["scale"] * 192)
            self.assertEqual(case["height"], case["sample"]["scale"] * 96)
            self.assertEqual(case["sample"]["pointer"], [0, 0])
            self.assertIsNone(case["sample"]["focus"])
        for key, bad in (("desktop", "main"), ("core", "preview")):
            with patch.dict(self.results["pins"], {key: bad}), patch(
                    "catalog.json.loads", return_value=self.results), self.assertRaises(ValueError):
                verify(self.directory)
        for field, bad in (("paths", []), ("paths", ["../x.png"] * 3), ("hashes", ["0"] * 3)):
            with patch.dict(self.results["cases"][0], {field: bad}), patch(
                    "catalog.json.loads", return_value=self.results), self.assertRaises(ValueError):
                verify(self.directory)

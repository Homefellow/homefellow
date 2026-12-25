#!/usr/bin/env python3
"""Checks the hand-kept entries of lists/vehicles-curated.json that vpic_refresh.py doesn't: each VIN maker code
against vPIC's DecodeWMI (the maker it names must be the make kept, and only that make), and each motorcycle make against vPIC's list
of motorcycle makes. Prints every disagreement; exits 1 if there is one.

    python3 lists/vpic_check.py
"""
import json
import sys
import time
import urllib.request
from pathlib import Path

API = "https://vpic.nhtsa.dot.gov/api/vehicles/"


def get(path):
    for wait in (1, 5, 30, 120):
        try:
            req = urllib.request.Request(API + path + ("&" if "?" in path else "?") + "format=json",
                                         headers={"User-Agent": "household-lists-refresh"})
            with urllib.request.urlopen(req, timeout=30) as r:
                time.sleep(0.4)
                return json.load(r)["Results"]
        except Exception:
            time.sleep(wait)
    raise SystemExit(f"could not fetch {path}")


def main():
    cur = json.loads((Path(__file__).parent / "vehicles-curated.json").read_text())
    bad = []
    for wmi, make in sorted(cur["vin_makes"].items()):
        results = get(f"DecodeWMI/{wmi}")
        names = {(r.get(k) or "").strip().lower() for r in results for k in ("Make", "CommonName")} - {""}
        # A code several makes share ("dodge, chrysler, jeep") can't name one: it isn't kept.
        if make.lower() not in names or any("," in n for n in names):
            bad.append(f"VIN maker {wmi}: kept as {make}, vPIC says {sorted(names) or 'nothing'}")
    moto = {(r.get("MakeName") or "").strip().lower() for r in get("GetMakesForVehicleType/motorcycle")}
    for m in cur["motorcycle"]["makes"]:
        # vPIC names some by their company: "Indian Motorcycle", "Zero Motorcycles".
        if m.lower() not in moto and not any(n.startswith(m.lower() + " motorcycle") for n in moto):
            bad.append(f"motorcycle make {m}: not in vPIC's motorcycle makes")
    print("\n".join(bad) or "all agree")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

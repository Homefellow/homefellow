#!/usr/bin/env python3
"""Fetches, from NHTSA's vPIC, every model each make in vehicles.json lists as a passenger car, a
multipurpose passenger vehicle (SUVs, minivans) or a truck (pickups, vans) in each model year, and writes them to
a raw file: {make: {model: {"years": [...], "types": [...]}}}. The refresh (vpic_refresh.py) reads it.

    python3 assets/lists/vpic_fetch.py FIRST_YEAR LAST_YEAR OUT.json

Run by hand, never by the tests. One request per make and year (which models), and one per make and type (which
type each model is), about 1,700 in all, one at a time with a pause: vPIC turns away a quicker caller for a while.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

TYPES = ["car", "mpv", "truck"]
API = "https://vpic.nhtsa.dot.gov/api/vehicles/GetModelsForMakeYear/make/{make}"


def get(path):
    url = API.format(make=urllib.parse.quote(path[0].lower())) + path[1] + "?format=json"
    for wait in (1, 5, 30, 120):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "household-lists-refresh"})
            with urllib.request.urlopen(req, timeout=30) as r:
                time.sleep(0.4)
                return json.load(r)["Results"]
        except Exception:
            time.sleep(wait)
    raise SystemExit(f"could not fetch {url}")


def main(first, last, out):
    makes = [m["name"] for m in json.loads((Path(__file__).parent / "vehicles-curated.json").read_text())["makes"]]
    raw = {}
    for make in makes:
        models = raw.setdefault(make, {})
        for year in range(first, last + 1):
            for r in get((make, f"/modelyear/{year}")):
                models.setdefault(r["Model_Name"].strip(), {"years": set(), "types": set()})["years"].add(year)
        for t in TYPES:
            for r in get((make, f"/vehicletype/{t}")):
                name = r["Model_Name"].strip()
                if name in models:
                    models[name]["types"].add(t)
        print(make, len(models), file=sys.stderr)
    Path(out).write_text(json.dumps({mk: {mo: {"years": sorted(v["years"]), "types": sorted(v["types"])} for mo, v in sorted(ms.items())}
                                     for mk, ms in sorted(raw.items())}, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]), sys.argv[3])

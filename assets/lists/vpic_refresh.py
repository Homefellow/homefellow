#!/usr/bin/env python3
"""Writes lists/vehicles.json from the hand-kept choices in lists/vehicles-curated.json and what vPIC says
(the raw file vpic_fetch.py writes).

    python3 lists/vpic_refresh.py RAW.json

For each model kept, the years are the runs of model years vPIC lists for it (gaps kept, so a year it wasn't sold
in is never offered), with the years of any other name vPIC files it under (`also_called`) and less the years it
wasn't sold in the US (`not_in_us`, each with its reason), and the body style kept
by hand is checked against vPIC's type for it (a few, listed with their reason in `type_overrides`, are known to differ): a sedan, hatchback, wagon, coupe or convertible must be a passenger
car there; an SUV or minivan a multipurpose passenger vehicle; a pickup a truck; a van a truck or an MPV. A model
vPIC doesn't have, or whose type disagrees, stops the refresh. Models vPIC has that aren't kept are listed, so
leaving one out is a choice.
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).parent
CLASS = {"sedan": {"car"}, "hatchback": {"car"}, "wagon": {"car"}, "coupe": {"car"}, "convertible": {"car"},
         "suv": {"mpv"}, "minivan": {"mpv"}, "pickup": {"truck"}, "van": {"truck", "mpv"}}


def runs(years):
    """Years as runs: [[2001, 2002], [2019, 2027]] for a model sold 2001 to 2002, then from 2019."""
    out = []
    for y in sorted(years):
        if out and y == out[-1][1] + 1:
            out[-1][1] = y
        else:
            out.append([y, y])
    return out


def write(out):
    """The list as JSON, one model to a line, so a refresh reads as a short diff."""
    j = lambda v: json.dumps(v, ensure_ascii=False, separators=(", ", ": "))
    lines = ["{", f' "version": {out["version"]},', ' "car": {', f'  "common": {j(out["car"]["common"])},', '  "makes": [']
    for i, mk in enumerate(out["car"]["makes"]):
        lines.append(f'   {{"name": {j(mk["name"])}, "models": [')
        lines += [f"    {j(m)}" + ("," if k < len(mk["models"]) - 1 else "") for k, m in enumerate(mk["models"])]
        lines.append("   ]}" + ("," if i < len(out["car"]["makes"]) - 1 else ""))
    lines += ["  ]", " },", f' "motorcycle": {j(out["motorcycle"])},', f' "bicycle": {j(out["bicycle"])},', f' "vin_makes": {j(out["vin_makes"])}', "}"]
    return "\n".join(lines) + "\n"


def main(raw_path):
    raw = json.loads(Path(raw_path).read_text())
    cur = json.loads((HERE / "vehicles-curated.json").read_text())
    problems, left_out, makes = [], [], []
    for make in cur["makes"]:
        name = make["name"]
        have = {m.lower(): (m, v) for m, v in raw.get(name, {}).items()}
        models = []
        for model, body in make["models"].items():
            hit = have.get(model.lower())
            if not hit:
                problems.append(f"{name} {model}: not in vPIC")
                continue
            vname, v = hit
            key = f"{name} {model}"
            if not (set(v["types"]) & CLASS[body]) and key not in cur.get("type_overrides", {}):
                problems.append(f"{key}: kept as {body}, vPIC says {v['types']}")
            # Its years: vPIC's own, with those it lists under another name, less those it wasn't sold in the US.
            years = set(v["years"])
            for other in cur.get("also_called", {}).get(key, []):
                years |= set(raw.get(name, {}).get(other, {}).get("years", []))
            if key in cur.get("not_in_us", {}):
                (a, b), _why = cur["not_in_us"][key]
                years -= set(range(a, b + 1))
            models.append({"name": model, "body": body, "years": runs(years)})
        kept = {m.lower() for m in make["models"]} | {m.lower() for m in make.get("left_out", [])}
        kept |= {o.lower() for k, names in cur.get("also_called", {}).items() if k.startswith(name + " ") for o in names}
        left_out += [f"{name} {m}" for m in raw.get(name, {}) if m.lower() not in kept]
        makes.append({"name": name, "models": sorted(models, key=lambda m: m["name"].lower())})
    for p in problems:
        print("problem:", p, file=sys.stderr)
    (HERE / "vpic-left-out.txt").write_text("\n".join(sorted(left_out)) + "\n")
    if problems:
        sys.exit(1)
    out = {"version": cur["version"], "car": {"common": cur["common"], "makes": makes}, "motorcycle": cur["motorcycle"],
           "bicycle": cur["bicycle"], "vin_makes": cur["vin_makes"]}
    (HERE / "vehicles.json").write_text(write(out))
    print(f"{len(makes)} makes, {sum(len(m['models']) for m in makes)} models; {len(left_out)} vPIC models left out (vpic-left-out.txt)")


if __name__ == "__main__":
    main(sys.argv[1])

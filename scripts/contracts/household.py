#!/usr/bin/env python3
"""Compile the shared manual picker tables for the two native clients.

Browser bundling already supports importing the JSON. Suggestions for a
specific family come from Rust and are deliberately absent from this file.
"""
from argparse import ArgumentParser
from pathlib import Path
import json
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "assets/lists/household.json"
CARE = "assets/lists/appliance-care.json"
HEADER = f"// Generated from {SOURCE} and {CARE} by scripts/contracts/household.py --write."
SOURCES = ("people", "residents", "animals", "vehicles", "motor", "appliances")
AREAS = ("kitchen", "systems", "vehicles", "pets", "care", "insurance", "services", "bills")


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Repeated key {key}")
        result[key] = value
    return result


def identifier(value):
    if not isinstance(value, str) or not re.fullmatch("[a-z][a-z0-9_]*", value):
        raise ValueError(f"Bad picker ID {value!r}")
    return f'"{value}"'


def catalog():
    data = json.loads((ROOT / SOURCE).read_text(), object_pairs_hook=unique)
    providers = json.loads((ROOT / "assets/lists/providers.json").read_text())
    if data["version"] != 1:
        raise ValueError("Unknown picker version")
    rules = data["providers"]
    if len({r["id"] for r in rules}) != len(rules):
        raise ValueError("Duplicate provider job")
    for rule in rules:
        if rule["group"] not in ("family", "house", "bills") or rule["area"] not in AREAS:
            raise ValueError(rule)
        if rule["targets"] not in data["targets"] or type(rule.get("wide", False)) is not bool:
            raise ValueError(rule)
        if bool(rule.get("field")) != (rule["id"] in providers["profiles"]):
            raise ValueError(f"Profile fields disagree with providers.json for {rule['id']}")
        for other in rule.get("related", []):
            if not any(r["id"] == other and rule["id"] in r.get("related", []) for r in rules):
                raise ValueError(f"Asymmetric reuse for {other}")
    for row in data["targets"].values():
        if type(row["whole"]) is not bool or not set(row["groups"]).issubset(SOURCES):
            raise ValueError(row)
    for focus, ref in data["coverage"].items():
        if focus not in providers["profiles"]["insurer"] or ref not in data["targets"]:
            raise ValueError(f"Invalid coverage {focus}")
    room = data["room"]
    if room["area"] not in AREAS or room["bookmark"] not in AREAS:
        raise ValueError(room)
    return data


def render(data, swift):
    namespace, vector, group = ("static let ", "[", ".") if swift else ("val ", "listOf(", "Source.")
    end = "]" if swift else ")"
    def array(values):
        return vector + ", ".join(map(identifier, values)) + end
    def table(name, types, values):
        result = ["    " + namespace + name + (f": [String: {types}] = [" if swift else " = mapOf(")]
        for key, value in values.items():
            result.append("        " + identifier(key) + (": " if swift else " to ") + value + ",")
        return result + ["    " + end]
    lines = [HEADER]
    if swift:
        lines += ["", "enum HouseholdRules {",
                  "    enum Source: Sendable { case " + ", ".join(SOURCES) + " }",
                  "    struct Targets: Sendable { let sources: [Source]; let whole: Bool }",
                  "    struct Job: Sendable {",
                  "        let group: String, area: String, target: String",
                  "        let wide: Bool, field: String?, related: [String]",
                  "    }"]
    else:
        lines += ["package org.homefellow.app.home", "", "internal object HouseholdRules {",
                  "    enum class Source { " + ", ".join(s.title() for s in SOURCES) + " }",
                  "    class Targets(val sources: List<Source>, val whole: Boolean)",
                  "    class Job(",
                  "        val group: String, val area: String, val target: String,",
                  "        val wide: Boolean, val field: String?, val related: List<String>,",
                  "    )"]
    targets = {}
    for name, row in data["targets"].items():
        sources = vector + ", ".join(group + (s if swift else s.title()) for s in row["groups"]) + end
        flag = json.dumps(row["whole"])
        targets[name] = f"Targets(sources: {sources}, whole: {flag})" if swift else f"Targets({sources}, {flag})"
    jobs = {}
    for job in data["providers"]:
        fields = {
            "group": identifier(job["group"]), "area": identifier(job["area"]),
            "target": identifier(job["targets"]), "wide": json.dumps(job.get("wide", False)),
            "field": identifier(job["field"]) if job.get("field") else ("nil" if swift else "null"),
            "related": array(job.get("related", [])),
        }
        jobs[job["id"]] = "Job(" + ", ".join((k + ": " if swift else "") + v for k, v in fields.items()) + ")"
    lines += table("targets", "Targets", targets)
    lines += table("coverage", "String", {k: identifier(v) for k, v in data["coverage"].items()})
    lines += table("jobs", "Job", jobs)
    lines.append("    " + namespace + "order = " + array(jobs))
    lines += table("equipment", "String", {k: identifier(a) for a, kinds in data["equipment"].items() for k in kinds})
    for key, value in data["room"].items():
        lines.append("    " + namespace + "room" + key.title() + " = " + identifier(value))
    lines.append("    " + namespace + "motor = " + array(data["motor"]))
    return "\n".join(lines + ["}", ""])


def check_care(care):
    if type(care["version"]) is not int or care["version"] != 1:
        raise ValueError("Unknown appliance catalog")
    for key in ("airMonths", "waterMonths", "fallbackDays"):
        if type(care[key]) is not int or care[key] not in range(1, 13):
            raise ValueError(key)
    offsets = care["firstMonths"]
    if set(offsets) != {"thisMonth", "oneToThree", "threeToSix", "thisYear"}:
        raise ValueError("Unknown completion estimates")
    for answer, months in offsets.items():
        if not isinstance(months, list) or len(months) != 12 or any(
            n is not None and (type(n) is not int or n < 1 or n > interval)
            for interval, n in enumerate(months, 1)
        ):
            raise ValueError(f"Invalid first reminder interval for {answer}")
    if offsets["thisMonth"] != list(range(1, 13)):
        raise ValueError("Missing filter intervals")
    if any(not isinstance(g["kinds"], list) or not g["kinds"] for g in care["places"]):
        raise ValueError("Missing appliance kind for room suggestions")
    kinds = [kind for group in care["places"] for kind in group["kinds"]]
    for group in (kinds, care["reminderKinds"]):
        if not isinstance(group, list) or not group or len(group) != len(set(group)):
            raise ValueError("Missing or repeated appliance kind")
        for kind in group:
            identifier(kind)
    if set(care["filterPlaces"]) != {"filter_location", "water_filter_location"}:
        raise ValueError("Unknown filter detail")
    for options in (care["defaultPlaces"], care["filterSizes"], *care["filterPlaces"].values(),
                    *(group["choices"] for group in care["places"])):
        if not isinstance(options, list) or not options or len(set(options)) != len(options) or not all(
            isinstance(v, str) and re.fullmatch("[A-Za-z0-9 ×-]+", v) and v.strip() for v in options
        ):
            raise ValueError("Invalid picker labels")


def care_table(data, swift):
    """Use the same literal data as the browser, offline and without a runtime resource loader."""
    prefix = "    static let " if swift else "    val "
    begin, end = ("[", "]") if swift else ("listOf(", ")")
    def array(items):
        return begin + ", ".join(json.dumps(v, ensure_ascii=False) if v is not None
                                 else ("nil" if swift else "null") for v in items) + end
    def table(name, data, element):
        decl = f": [String: [{element}]] = [" if swift else f" = mapOf<String, List<{element}>>("
        return [prefix + name + decl, *[
            '        "' + key + ('": ' if swift else '" to ') + array(values) + ','
            for key, values in data.items()
        ], '    ' + end]

    lines = ["", f"// {CARE}", "enum ApplianceCare {" if swift else "internal object ApplianceCare {"]
    for key in ("airMonths", "waterMonths"):
        lines.append(prefix + key + " = " + str(data[key]))
    for key in ("reminderKinds", "filterSizes", "defaultPlaces"):
        lines.append(prefix + key + " = " + array(data[key]))
    lines += table("filterPlaces", data["filterPlaces"], "String")
    lines += table("places", {k: group["choices"] for group in data["places"] for k in group["kinds"]}, "String")
    count = len(data["firstMonths"]["thisMonth"])
    lines.append(prefix + "intervals = " + ("1..." if swift else "1..") + str(count))
    return "\n".join(lines + ["}", ""])


def main():
    args = ArgumentParser(description=__doc__)
    args.add_argument("--write", action="store_true")
    write = args.parse_args().write
    data = catalog()
    care = json.loads((ROOT / CARE).read_text(), object_pairs_hook=unique)
    check_care(care)
    outputs = {
        "ios/Core/HouseholdRules.swift": render(data, swift=True) + care_table(care, swift=True),
        "android/app/src/main/java/org/homefellow/app/home/HouseholdRules.kt": render(data, swift=False) + care_table(care, swift=False),
    }
    for file, contents in outputs.items():
        path = ROOT / "apps" / file
        if write:
            path.write_text(contents)
        elif not path.is_file() or path.read_bytes() != contents.encode():
            print(f"Stale {file}. Run python3 scripts/contracts/household.py --write", file=sys.stderr)
            return 1
    print("Checked Household area, appliance and provider tables.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Structural checks for typed mobile adapters, generated from the Rust model.

Domain models stay where the clients use them. Transports check the complete
record before projecting even a single field or ignoring a success payload.
A named record compiles to one function. Renaming a field affects one line.
"""
import json

from clients import camel


def reachable(doc, roots):
    """Never link web-only assets or test records into the shipped clients."""
    todo = list(roots)
    seen = set()
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        if name in doc["bases"]:
            todo.append(doc["bases"][name])
        todo.extend(doc["aliases"].get(name, {}).get("members", []))
        todo.extend(f["type"] for f in doc["records"].get(name, {}).values())
        todo.extend(doc["choices"].get(name, {}).get("cases", {}).values())
    return seen


def validators(doc, swift):
    operations = {k: op["boundary"] for k, op in doc["operations"].items()
                  if op["route"] != "Browser"}
    needed = reachable(doc, {v[key] for v in operations.values() for key in ("request", "success")})
    functions = doc["records"].keys() | doc["choices"].keys() | doc["variants"].keys() | doc["aliases"].keys()
    emit = []
    if swift:
        emit += ["enum WireModels {", "    static func shape(_ operation: CoreOperation) -> WireShape {",
                 "        switch operation {"]
    else:
        emit += ["package org.homefellow.app.core", "",
                 "import org.json.JSONObject", "", "internal object WireModels {",
                 "    fun shape(operation: CoreOperation): WireShape = when (operation) {"]

    def rule(name):
        method = "read" + name
        if name in functions:
            return method if swift else "::" + method
        return ("WireAtom." if swift else "WireAtom::") + method

    for k, data in operations.items():
        name = camel(k)
        secret = data.get("secret")
        args = [rule(data["request"]), rule(data["success"])]
        allow_error = "error" in doc["records"].get(data["success"], {})
        if secret or allow_error:
            args.append(json.dumps(secret) if secret else ("nil" if swift else "null"))
        if allow_error:
            args.append("true")
        key = f"case .{name}: return" if swift else "CoreOperation." + name[0].upper() + name[1:] + " ->"
        emit.append(f"        {key} WireShape({', '.join(args)})")
    # Both native compilers reject omissions. Never generate a default arm.
    emit.extend(["        }", "    }"] if swift else ["    }"])
    for name in sorted(functions & needed):
        emit += ["", (f"    private static func read{name}(_ value: Any) -> Bool {{" if swift
                     else f"    private fun read{name}(value: Any): Boolean {{")]
        if name in doc["aliases"]:
            spec = doc["aliases"][name]
            members = [rule(m) for m in spec["members"]]
            if spec["form"] == "TaggedOrLegacy":
                primary, legacy = spec["members"]
                tag = json.dumps(doc["choices"][primary]["tag"])
                test = (f'(value as? [String: Any])?[{tag}] != nil ? read{primary}(value) : read{legacy}(value)' if swift else
                        f'if ((value as? JSONObject)?.has({tag}) == true) read{primary}(value) else read{legacy}(value)')
            elif spec["form"] == "Exact":
                target = spec["members"][0]
                keys = ", ".join(map(json.dumps, doc["records"][target]))
                test = (f'read{target}(value) && WireAtom.only(value, [{keys}])' if swift else
                        f'read{target}(value) && WireAtom.only(value, setOf({keys}))')
            elif spec["form"] in {"Dictionary", "Array"}:
                kind = spec["form"]
                test = f"WireAtom.read{kind}(value, {members[0]})"
            else:
                test = " || ".join(m.replace("::", ".").lstrip(".") + "(value)" for m in members)
            emit.append("        return " + test)
        elif name in doc["variants"]:
            options = ", ".join(map(json.dumps, doc["variants"][name]))
            emit += ['        guard let word = value as? String else { return false }',
                     '        switch word {', f'        case {options}: return true',
                     '        default: return false', '        }'] if swift else [
                         '        return when (value) {', f'            {options} -> true',
                         '            else -> false', '        }']
        elif name in doc["choices"]:
            choice = doc["choices"][name]
            tag = json.dumps(choice["tag"])
            emit += [f'        switch (value as? [String: Any])?[{tag}] as? String {{'] if swift else [
                f'        return when ((value as? JSONObject)?.opt({tag})) {{']
            for key, arm in choice["cases"].items():
                word = json.dumps(key)
                emit += [f'        case {word}: return read{arm}(value)' if swift else
                         f'            {word} -> read{arm}(value)']
            emit += ["        default: return false", "        }"] if swift else [
                "            else -> false", "        }"]
        else:
            fields = doc["records"][name]
            if base := doc["bases"].get(name):
                fields = {k: v for k, v in fields.items() if k not in doc["records"][base]}
                emit += [f"        guard read{base}(value) else {{ return false }}" if swift else
                         f"        if (!read{base}(value)) return false"]
            if fields:
                emit += ["        guard let row = WireFields(value) else { return false }" if swift else
                         "        val row = WireFields(value as? JSONObject ?: return false)"]
            else:
                emit += ["        return value is " + ("[String: Any]" if swift else "JSONObject")]
            if selection := doc["alternatives"].get(name):
                names = ", ".join(f'"{k}"' for k in selection["keys"])
                reset = str(selection["reset"]).lower()
                emit += [f"        guard row.alternatives([{names}], reset: {reset}) else {{ return false }}" if swift else
                         f"        if (!row.alternatives(listOf({names}), reset = {reset})) return false"]
            for key, field in fields.items():
                kind, presence = field["type"], field["presence"]
                mode = ("." if swift else "Presence.") + presence
                many = ", true" if field["list"] else ""
                test = f'row.check("{key}", {rule(kind)}, {mode}{many})'
                emit += [f"        guard {test} else {{ return false }}" if swift else
                         f"        if (!{test}) return false"]
            if fields:
                emit.append("        return true")
        emit.append("    }")
    return "\n".join(emit + ["}", ""])

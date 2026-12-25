"""Generated V1 models at the existing native and browser transport boundaries."""
from clients import APP, camel

KT = APP / "android/app/src/main/java/org/homefellow/app"
SWIFT = APP / "ios/Core"
WEB = APP / "web/ui/contracts"
HEADER = "// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write."


def pascal(word):
    name = camel(word)
    return name[0].upper() + name[1:]


def refusals(doc):
    words = doc["refusals"]
    cases = "\n".join("    case " + ", ".join(
        ("`protocol`" if w == "protocol" else camel(w)) for w in words[i:i+5]
    ) for i in range(0, len(words), 5))
    table = "\n".join(f'        "{w}": .{camel(w)},' for w in words)
    swift = f'''{HEADER}
enum RefusalCode: Hashable, Sendable {{
{cases}
    case unknown(String)

    private static let byWord: [String: RefusalCode] = [
{table}
    ]

    init(word: String) {{ self = Self.byWord[word] ?? .unknown(word) }}
}}
'''
    cases = "\n".join(f'    data object {pascal(w)} : RefusalCode("{w}")' for w in words)
    table = "\n".join("            " + ", ".join(pascal(w) for w in words[i:i+5]) + ","
                      for i in range(0, len(words), 5))
    kotlin = f'''{HEADER}
package org.homefellow.app.core

sealed class RefusalCode(val wire: String) {{
{cases}
    data class Unknown(val raw: String) : RefusalCode(raw)
    val isNoConnection: Boolean get() = this == Offline || this == NoAnswer || this == WaitUntil

    companion object {{
        // Deferred so a subclass may finish its own initialization first.
        val ALL: List<RefusalCode> by lazy {{ listOf(
{table}
        ) }}

        private val byWire by lazy {{ ALL.associateBy {{ it.wire }} }}
        fun fromWire(word: String): RefusalCode = byWire[word] ?: Unknown(word)
    }}
}}
'''
    cases = "\n".join(f"  '{word}'," for word in words)
    web = f"""{HEADER}
import * as d from '../decode'

const codes = [
{cases}
] as const
export const knownRefusal = d.oneOf(...codes)
export type RefusalCode = (typeof codes)[number] | {{ unknown: string }}
export function refusalCode(word: string): RefusalCode {{
  return knownRefusal(word) ? word : {{ unknown: word }}
}}
export const failure = d.shape({{ error: d.nonempty, message: d.text, detail: d.optional(d.object) }})
"""
    return {SWIFT / "RefusalCode.swift": swift,
            KT / "core/RefusalCode.kt": kotlin, WEB / "refusals.ts": web}


# A request encodes the domain draft. A receipt decodes mandatory keys
# explicitly, including a present null for a change with no Undo.
def automatic(fields, swift):
    """Generate the core's replacement test. Providers still check their own bytes and version."""
    conditions = []
    for key, field in fields.items():
        name = camel(key)
        rule = field.get("automatic")
        if rule is None or rule == "Info":
            continue
        conditions.append({"Yes": name, "No": "!" + name, "Zero": name + (" == 0" if swift else " == 0L"),
                           "Empty": name + (".isEmpty" if swift else ".isEmpty()")}[rule])
    if not conditions:
        return []
    body = "\n            && ".join(" && ".join(conditions[i:i+4]) for i in range(0, len(conditions), 4))
    return ["", "    var ready: Bool {", "        " + body, "    }"] if swift else [
        "    val ready: Boolean get() =", "        " + body, "",
    ]


def swift_receipt(name, fields):
    read, properties = [], []
    hex_field = False
    for key, field in fields.items():
        prop = camel(key)
        kind, mode = field["type"], field["presence"]
        ty = {"RowId": "RowID", "EntryId": "EntryID", "Flag": "Bool", "Revision": "String",
              "Text": "String", "Digest": "String", "Natural": "UInt64", "Positive": "UInt64",
              "Uint": "UInt32", "Gap": "[UInt64]", "BackupCoverage": "WireBackupCoverage"}[kind]
        if mode not in {"Required", "Nullable", "Optional", "Legacy"}:
            raise ValueError(f"Unsupported receipt field {key}")
        if field["list"]:
            ty = f"[{ty}]"
        decl = ty + ("" if mode == "Required" else "?")
        properties.append(f"    let {prop}: {decl}")
        value = f"try c.decode({decl if mode == 'Nullable' else ty}.self, forKey: .{prop})"
        if mode in {"Optional", "Legacy"}:
            value = f"c.contains(.{prop}) ? {value} : nil"
        read.append(f"        {prop} = {value}")
        invalid = None
        if kind in ("RowId", "EntryId", "Revision", "Digest"):
            hex_field = True
            length = 64 if kind in {"Revision", "Digest"} else 32
            invalid = f"!Self.isHex({prop}, length: {length})"
        elif kind == "Positive":
            invalid = f"{prop} == 0"
        elif kind == "Gap":
            invalid = f"{prop}.contains(where: {{ $0.count != 2 || $0[0] == 0 || $0[1] < $0[0] }})"
        if invalid:
            condition = f"if let {prop}, " if mode != "Required" else "if "
            read.extend([f"        {condition}{invalid} {{",
                         f'            throw DecodingError.dataCorruptedError(forKey: .{prop}, in: c, debugDescription: "Invalid {key}")',
                         "        }"])
    traits = "Codable, Hashable" if name == "BackupCoverage" else "Decodable"
    lines = [f"struct Wire{name}: {traits}, Sendable {{", *properties, *automatic(fields, True),
             "", "    private enum CodingKeys: String, CodingKey {",
             "        case " + ", ".join(camel(key) for key in fields), "    }", "",
             "    init(from decoder: Decoder) throws {",
             "        let c = try decoder.container(keyedBy: CodingKeys.self)", *read, "    }"]
    if hex_field:
        lines.extend(["", "    private static func isHex(_ value: String, length: Int) -> Bool {",
                      "        value.utf8.count == length && value.utf8.allSatisfy { (48...57).contains($0) || (97...102).contains($0) }",
                      "    }"])
    return "\n".join(lines + ["}", ""])


def kotlin_receipt(name, fields):
    properties, read, helpers = [], [], []
    for key, field in fields.items():
        kind, mode = field["type"], field["presence"]
        ty = {"RowId": "String", "EntryId": "String", "Flag": "Boolean", "Revision": "String",
              "Text": "String", "Digest": "String", "Natural": "Long", "Positive": "Long",
              "Uint": "Long", "Gap": "LongRange", "BackupCoverage": "WireBackupCoverage"}[kind]
        if field["list"]:
            if kind != "Gap":
                raise ValueError(f"Unsupported list element {kind}")
            ty = f"List<{ty}>"
        properties.append(f"    val {camel(key)}: {ty}{'' if mode == 'Required' else '?'},")
        if kind in {"RowId", "EntryId", "Revision"}:
            length = 64 if kind == "Revision" else 32
            value = f'hex(reply, "{key}", {length})'
        elif kind in {"Flag", "Text", "Digest", "Natural", "Positive", "Uint"}:
            reader = {"Flag": "flagField", "Text": "textField", "Digest": "revisionField"}.get(kind, "countField")
            value = f'reply.{reader}("{key}")'
            if kind in {"Positive", "Uint"}:
                condition = "it > 0" if kind == "Positive" else "it <= 0xffffffffL"
                value += f'.takeIf {{ {condition} }} ?: unreadable("{key}")'
        elif kind == "Gap":
            value = f'gaps(reply.optJSONArray("{key}") ?: unreadable("{key}"))'
            helpers.extend([
                "        private fun gaps(rows: org.json.JSONArray) = List(rows.length()) { i ->",
                '            val pair = rows.optJSONArray(i)?.takeIf { it.length() == 2 } ?: unreadable("gaps")',
                "            fun end(index: Int) = when (val n = pair.opt(index)) {",
                "                is Int -> n.toLong()", "                is Long -> n",
                '                else -> unreadable("gaps")', "            }",
                '            (end(0)..end(1)).takeIf { it.first > 0 && !it.isEmpty() } ?: unreadable("gaps")',
                "        }", "",
            ])
        else:
            value = f'Wire{kind}.decode(reply.optJSONObject("{key}") ?: unreadable("{key}"))'
        if mode == "Nullable":
            value = f'if (reply.has("{key}") && reply.isNull("{key}")) null else {value}'
        elif mode in {"Optional", "Legacy"}:
            value = f'if (reply.has("{key}")) {value} else null'
        read.append(f"                {camel(key)} = {value},")
    if name == "ServiceReceipt":
        helpers.extend([
            "        private fun hex(reply: JSONObject, key: String, length: Int) = reply.textField(key).also { value ->",
            "            if (value.length != length || value.any { it !in '0'..'9' && it !in 'a'..'f' }) unreadable(key)",
            "        }", "",
        ])
    return "\n".join([
        f"internal data class Wire{name}(", *properties, ") {", *automatic(fields, False), "    companion object {",
        *helpers, f"        fun decode(reply: JSONObject): Wire{name} {{",
        *(['            if (!reply.flagField("ok")) unreadable("ok")'] if name == "ServiceReceipt" else []),
        f"            return Wire{name}(", *read, "            )", "        }", "    }", "}", "",
    ])


def web_backup(records):
    lines = [HEADER, "import * as d from '../decode'", "import { backupBytes } from './storage'", ""]
    for name in ("PreparedBackup", "ExportedBackup"):
        prop = name[0].lower() + name[1:]
        lines.append(f"export const {prop} = d.shape({{")
        for key, field in records[name].items():
            if field["presence"] != "Required" or field["list"]:
                raise ValueError(f"Unexpected browser export field {key}")
            check = {"Natural": "d.natural", "Yes": "d.yes", "Flag": "d.flag",
                     "BackupBytes": "backupBytes"}[field["type"]]
            lines.append(f"  {key}: {check},")
        lines.extend(["})", f"export type {name} = d.Checked<typeof {prop}>", ""])
    return "\n".join(lines)


def web_receipt(fields):
    members = []
    for key, field in fields.items():
        check = {"RowId": "d.rowId", "EntryId": "d.rowId", "Flag": "d.flag", "Revision": "d.revision"}[field["type"]]
        if field["presence"] in {"Nullable", "Optional"}:
            check = f"d.{field['presence'].lower()}({check})"
        members.append(f"  {key}: {check},")
    return "\n".join([HEADER, "import * as d from '../decode'", "", "export const serviceReceipt = d.shape({",
                      *members, "})", "export type ServiceReceipt = d.Checked<typeof serviceReceipt>", ""])


def outputs(doc, generated=None):
    from native import validators
    from browser import validators as web
    records = doc["records"]
    files = {
        **refusals(doc),
        SWIFT / "Models/WireModels.swift": HEADER + "\n\n" + validators(doc, True),
        KT / "core/WireModels.kt": HEADER + "\n" + validators(doc, False),
        WEB / "serviceReceipt.ts": web_receipt(records["ServiceReceipt"]),
        WEB / "backupReceipt.ts": web_backup(records),
        WEB / "wire.ts": HEADER + "\n" + web(doc, generated),
    }
    for name, models in {"ServiceReceipt": ["ServiceReceipt"],
                         "BackupReceipt": ["BackupCoverage", "BackupReceipt"]}.items():
        swift = "\n".join(swift_receipt(model, records[model]) for model in models)
        kotlin = "\n".join(kotlin_receipt(model, records[model]) for model in models)
        files[SWIFT / f"Models/Wire{name}.swift"] = HEADER + "\n\n" + swift
        files[KT / f"core/Wire{name}.kt"] = HEADER + "\npackage org.homefellow.app.core\n\nimport org.json.JSONObject\n\n" + kotlin
    return files

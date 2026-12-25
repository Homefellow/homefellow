"""Generate TypeScript guards with inferred field types from the compiled Rust models.

Use the same small predicates as the existing domain adapters. Emit only
the browser graph and fail on missing references or a dependency cycle.
"""
from inventory import browser

ATOM = {
    "Text": "d.text", "Nonempty": "w.nonempty", "Flag": "d.flag", "Yes": "d.yes", "No": "w.no",
    "RowId": "d.rowId", "EntryId": "d.rowId", "Revision": "d.revision", "DeliveryId": "w.token",
    "Integer": "d.integer", "Natural": "d.natural", "Positive": "w.positive", "Uint": "d.uint",
    "Day": "d.fullDate", "Wall": "d.wallTime", "Moment": "d.moment", "PartialDate": "w.partial",
    "Length": "d.cycle", "Hour": "w.hour", "Minute": "w.minute", "DistanceUnit": "w.unit",
    "EmptyList": "w.empty", "NullValue": "w.nil", "Diagnostic": "w.diagnostic",
    "Matrix": "w.matrix", "Jpeg": "proof", "BackupBytes": "backupBytes", "BrowserActions": "w.actions",
}


def declarations(doc, lines, ready):
    """Emit a guard and its dependencies once per TypeScript module."""
    building = set()

    def field(spec):
        check = model(spec["type"])
        if spec["list"]:
            check = f"d.arrayOf({check})"
        mode = spec["presence"]
        if mode in {"Nullable", "Maybe", "Replace"}:
            check = f"d.nullable({check})"
        if mode not in {"Required", "Nullable"}:
            check = f"d.optional({check})"
        return check

    def fields(name, exact=False):
        entries = [f"  {k}: {field(v)},\n" for k, v in doc["records"][name].items()]
        if not entries:
            return "w.emptyObject" if exact else "d.shape({})"
        start = "d.closedFields(undefined, {" if exact else "d.shape({"
        return start + "\n" + "".join(entries) + "})"

    def alias(spec):
        form = spec["form"]
        names = spec["members"]
        if form == "Exact":
            return fields(names[0], exact=True)
        ref = [model(m) for m in names]
        if form == "Dictionary":
            return f"d.dictionary({ref[0]})"
        if form == "Array":
            return f"d.arrayOf({ref[0]})"
        if form == "Projection":
            return ref[0]
        if form == "TaggedOrLegacy":
            tag = doc["choices"][names[0]]["tag"]
            return f"w.legacy('{tag}', {ref[0]}, {ref[1]})"
        if form != "Either":
            raise ValueError(f"Unsupported web composition {form}")
        return "w.anyOf(" + ", ".join(ref) + ")"

    def model(name):
        if name in ready:
            return ready[name]
        if name in building:
            raise ValueError(f"Circular browser record {name}")
        building.add(name)
        symbol = "v" + name
        if name in doc["records"]:
            rhs = fields(name)
            if alt := doc["alternatives"].get(name):
                words = ", ".join(repr(k) for k in alt["keys"])
                reset = str(alt["reset"]).lower()
                inner = symbol + "Fields"
                lines.append(f"const {inner} = {rhs}")
                rhs = f"w.select({inner}, [{words}], {reset})"
        elif name in doc["choices"]:
            spec = doc["choices"][name]
            values = [f"  {k}: {model(arm)},\n" for k, arm in spec["cases"].items()]
            rhs = f"d.variants('{spec['tag']}', {{\n" + "".join(values) + "})"
        elif name in doc["aliases"]:
            rhs = alias(doc["aliases"][name])
        else:
            options = [repr(v) for v in doc["variants"][name]]
            rhs = "d.oneOf(" + ", ".join(options) + ")"
            if len(f"const {symbol} = {rhs}") > 105:
                rhs = "d.oneOf(\n" + "".join(f"  {v},\n" for v in options) + ")"
        lines.append(f"const {symbol} = {rhs}")
        building.remove(name)
        ready[name] = symbol
        return symbol

    return model


def repeat_problem(doc):
    # The agenda and the event detail projection use this same nested guard.
    lines = ["", "// Compiled recurrence diagnostics"]
    model = declarations(doc, lines, dict(ATOM))
    symbol = model("RepeatProblem")
    lines.append(f"export const repeatProblem = {symbol}")
    return lines


def validators(doc, generated=None):
    lines = [
        "import * as d from '../decode'",
        "import { proof } from './selectedPhotos'",
        "import { backupBytes } from './storage'",
        "import { repeatProblem } from './records'",
        "import * as w from './wireFields'",
        "",
    ]
    model = declarations(doc, lines, {**ATOM, "RepeatProblem": "repeatProblem"})
    entries = []
    for name in sorted(browser(generated)):
        row = doc["operations"][name]
        signature = row.get("browser", row["boundary"])
        key = "group" if name == "apply_edits" else name
        args = model(signature["request"])
        reply = model(signature["success"])
        entries.append(f"  {key}: {{ args: {args}, reply: {reply} }},")
    lines.extend(["", "export const wire = {", *entries, "}", "",
                  "export type WireKey = keyof typeof wire",
                  "export type WireInput<K extends WireKey> = d.Checked<(typeof wire)[K]['args']>",
                  "export type WireReply<K extends WireKey> = d.Checked<(typeof wire)[K]['reply']>", ""])
    return "\n".join(lines)

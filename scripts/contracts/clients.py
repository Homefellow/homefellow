#!/usr/bin/env python3
"""Generate typed client bindings from the compiled V1 command contract, offline.

Run without arguments to check tracked output. Only --write changes files.
"""
import argparse
from dataclasses import dataclass
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
HEADER = "// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.\n"
APP = ROOT / "apps"


@dataclass(frozen=True)
class Operation:
    name: str
    kind: str
    delivery: str
    fields: tuple[tuple[str, str], ...]
    reply: str
    flat: bool
    app: str
    effect: str
    access: str
    browser_retry: bool


ENVELOPE_READERS = {"payload", "event_form", "list_addition", "card_form", "photo_form"}


def catalog(doc) -> list[Operation]:
    """Reconstruct positional calls without relying on Rust source formatting or JSON object order."""
    entries = doc["operations"]
    names = doc.get("native_order")
    native = sorted(name for name, row in entries.items() if row["route"] != "Browser")
    if not native or not isinstance(names, list) or sorted(names) != native:
        raise ValueError("Invalid native operation order")
    result = []
    inputs = set()
    for name in names:
        row = entries[name]
        if row["route"] not in {"Read", "Write", "LocalWrite", "Identity"}:
            raise ValueError(f"Unknown route for {name}")
        sig = row.get("signature", {})
        delivery = sig.get("delivery", "")
        fields = sig.get("fields", {})
        order = sig.get("order", [])
        if "signature" in row:
            if (delivery not in {"direct", "retry", "native_retry"} or not sig.get("reply") or
                    not sig.get("input") or sig["input"] in inputs or
                    not isinstance(sig.get("order"), list) or not isinstance(sig.get("fields"), dict) or
                    sorted(order) != sorted(fields)):
                raise ValueError(f"Invalid compiled signature for {name}")
            inputs.add(sig["input"])
        flat = any(reader in ENVELOPE_READERS for _, reader in fields.values())
        if flat and len(order) != 1:
            raise ValueError(f"An envelope record must be the only input of {name}")
        members = tuple((key, fields[key][0]) for key in order)
        # Native retries can use a single enclosing group on the browser.
        result.append(Operation(name, row["route"], delivery.removeprefix("native_"), members,
                                sig.get("reply", ""), flat, row["app"], row["effect"],
                                row["access"], delivery == "retry"))
    return result


def camel(name: str) -> str:
    head, *tail = name.split("_")
    return head + "".join(word.capitalize() for word in tail)


def native_sync(*, swift: bool) -> str:
    """Shared native refresh and file-transfer decisions over Rust's wire tags."""
    groups = {
        "membership": ("type", ["joined", "removed", "this_device_removed", "recovery_changed"]),
        "unanswered": ("reason", ["no_answer", "offline", "wait_until"]),
        "mayTransferFiles": ("reason", ["gap", "more_to_do", "stale_requests", "waiting_for_copy"]),
    }
    source = (ROOT / "crates/commands/src/args.rs").read_text().partition("pub fn event(")[2]
    # A device deliberately placed offline returns early from the native adapter.
    adapter = (ROOT / "crates/ffi/src/commands.rs").read_text()
    source += adapter.partition("fn sync(")[2].partition("\n    }")[0]
    lines = ["// Generated from Rust sync replies by scripts/contracts/clients.py --write."]
    if swift:
        lines += ["", "enum SyncSignals {"]
    else:
        lines += ["package org.homefellow.app.core", "", "internal object SyncSignals {"]
    for name, (field, tags) in groups.items():
        for tag in tags:
            if not re.search(rf'"{field}"\s*:\s*"{tag}"', source):
                raise ValueError(f"Missing sync {field} {tag}")
        items = ", ".join(f'"{tag}"' for tag in tags)
        lines.append(f"    static let {name}: Set<String> = [{items}]" if swift
                     else f"    val {name} = setOf({items})")
    return "\n".join(lines + ["}", ""])


def swift(ops: list[Operation]) -> str:
    types = {
        "RowId": "RowID", "EntryId": "EntryID", "PageEdit": "EntityPageEdit",
        "EntityType": "EntityType", "Vec<Option<RowId>>": "[RowID?]",
        "ApplianceChoices": "ApplianceChoices",
        "NewEntity": "NewEntity", "Option<AddedWith>": "AddedWith?",
        "Vec<String>": "[String]",
        "ContactsFilter": "ContactsFilter",
        "CardYearForm": "CardYearForm",
        "CsvImport": "CsvImport",
        "CsvExport": "CsvExport",
        "NewContact": "NewContact",
        "ContactChange": "ContactChange",
        "HouseholdChange": "HouseholdChange",
        "QuestionLimit": "Int", "GuidedAnswer": "GuidedAnswer",
        "PhotoCollectionsFilter": "PhotoCollectionsFilter",
        "NewPhotoCollection": "NewPhotoCollection",
        "PhotoCollectionChange": "PhotoCollectionChange",
        "PhotoPickForm": "PhotoPickForm",
        "VoteState": "Bool?",
        "LegacyTickFlag": "Bool",
        "Moment": "Moment", "DefaultOff": "Bool",
        "ListAddition": "ListAddition",
        "FullDate": "Day", "Option<Date>": "PartialDate?",
        "LegacyTickDay": "Day",
        "Option<RowId>": "RowID?",
        "Option<EntryId>": "EntryID?",
        "Option<Reminder>": "ReminderReview?",
        "LegacyRevision": "String",  # A new removal always requires review.
        "String": "String",
        "Option<String>": "String?",
        "ServiceDraft": "ServicePayload",
        "Option<bool>": "Bool?",
        "ListForm": "FamilyListForm",
        "EventCreation": "EventCreation",
        "NewTodo": "NewTodo",
        "TodoChange": "TodoChange",
    }
    members = {
        "Agenda": "agenda",
        "GuidedQuestions": "questions", "DetailFields": "details",
        "PhotoCollections": "collections", "PhotoCollectionPage": None,
        "AddedPhotoCollection": None, "AddedPhotoPick": None, "PhotoVoted": None,
        "Contact": "contact", "Contacts": "contacts", "AddedContact": None,
        "CsvPreview": "preview", "CsvImported": None, "CsvExported": None,
        "RegistrationPlan": None, "AppliancePlan": None, "ServiceDelivery": None, "ServiceAcknowledged": None,
        "ServiceReceipt": None, "PeopleMerged": None, "Undone": None, "EventAdded": None, "CompletedTodo": None, "Done": None, "AddedTodo": None, "EntityPage": "page",
    }
    lines = [HEADER, "enum CoreOperation: String, Sendable {"]
    for op in ops:
        value = f' = "{op.name}"' if "_" in op.name else ""
        lines.append(f"    case {camel(op.name)}{value}")
    lines.append("}")
    for op in ops:
        if not op.reply:
            continue
        parameters = ", ".join(f"{camel(key)}: {types[ty]}" for key, ty in op.fields)
        member = members[op.reply]
        reply = {"ServiceReceipt": "Done", "DetailFields": "[DetailField]", "GuidedQuestions": "[GuidedQuestion]", "CompletedTodo": "Done", "Contacts": "[Contact]", "PhotoCollections": "[PhotoCollection]"}.get(op.reply, op.reply)
        access = f'"{member}"' if member else "nil"
        saves = "true" if op.delivery == "retry" else "false"
        if op.reply == "ServiceReceipt":
            model = "Wire" + camel(op.name)[0].upper() + camel(op.name)[1:]
            lines += [
                "",
                f"extension CoreRequest where Reply == {reply} {{",
                f"    static func {camel(op.name)}({parameters}) -> Self {{",
                f"        let input = {model}(",
                "            " + ", ".join(f"{camel(key)}: {camel(key)}" for key, _ in op.fields),
                "        )",
                f"        return Self(command: Command(.{camel(op.name)}, saves: true, payload: input), member: nil, decode: {{ data in",
                "            try CoreJSON.decoder.decode(WireServiceReceipt.self, from: data).saved(for: input.expectedID)",
                "        })", "    }", "}", "",
                f"struct {model}: Encodable, Sendable {{",
                *[f"    let {camel(key)}: {types[ty]}" for key, ty in op.fields],
                "}",
            ]
            continue
        if op.flat:
            lines += [
                "",
                f"extension CoreRequest where Reply == {reply} {{",
                f"    static func {camel(op.name)}({parameters}) -> Self {{",
                f"        Self(command: Command(.{camel(op.name)}, saves: {saves}, payload: {camel(op.fields[0][0])}), member: {access})",
                "    }", "}",
            ]
            continue
        binding = "var" if any(types[ty].endswith("?") for _, ty in op.fields) else "let"
        lines += [
            "",
            f"extension CoreRequest where Reply == {reply} {{",
            f"    static func {camel(op.name)}({parameters}) -> Self {{",
            f"        {binding} command = Command(.{camel(op.name)}, saves: {saves}, [",
        ]
        for key, ty in op.fields:
            if not types[ty].endswith("?"):
                lines.append(f'            "{key}": {camel(key)},')
        lines.append("        ])")
        for key, ty in op.fields:
            if types[ty].endswith("?"):
                lines.append(f'        if let {camel(key)} {{ command.fields["{key}"] = {camel(key)} }}')
        lines += [f"        return Self(command: command, member: {access})", "    }", "}"]
    return "\n".join(lines) + "\n"


def kotlin(ops: list[Operation]) -> str:
    lines = [HEADER.rstrip(), "package org.homefellow.app.core", "", "enum class CoreOperation(val wire: String) {"]
    for op in ops:
        name = camel(op.name)
        lines.append(f'    {name[0].upper()}{name[1:]}("{op.name}"),')
    lines.append("}")
    return "\n".join(lines) + "\n"


# Local ownership of native actions. A package owns its request fields and
# decoder. Wire types and the decision to use a retry token come from Rust.
def kotlin_package(op: Operation) -> str:
    if op.name in {
        "photo_collections", "photo_collection", "add_photo_collection", "change_photo_collection",
        "remove_photo_collection", "add_photo_pick", "remove_photo_pick", "toggle_photo_vote",
    }:
        return "photos"
    if op.name in {
        "contacts_list", "contact_get", "add_contact", "change_contact", "remove_contact",
        "set_contact_tags", "set_card_year", "contacts_preview_csv", "contacts_import_csv", "contacts_export_csv",
    }:
        return "contacts"
    if op.name in {"agenda", "add_event", "add_todo", "change_todo", "remove_todo", "tick", "skip"}:
        return "today"
    if op.name in {
        "save_list", "remove_list", "add_list_items", "tick_list_item",
        "edit_list_item", "remove_list_item", "clear_ticked",
        "tick_chore", "take_back_star", "give_reward", "undo", "undo_on_screen",
    }:
        return "family"
    return "home"


def kotlin_requests(ops: list[Operation], package: str) -> str:
    types = {
        "RowId": "String", "EntryId": "String", "PageEdit": "EntityPageEdit",
        "EntityType": "HomeEntityType", "Vec<Option<RowId>>": "List<String?>",
        "ApplianceChoices": "ApplianceChoices",
        "NewEntity": "NewEntity", "Option<AddedWith>": "AddedWith?",
        "Vec<String>": "List<String>",
        "ContactsFilter": "ContactsFilter",
        "CardYearForm": "CardYearForm",
        "CsvImport": "CsvImportRequest",
        "CsvExport": "CsvExportRequest",
        "NewContact": "NewContact",
        "ContactChange": "ContactChange",
        "HouseholdChange": "HouseholdChange",
        "QuestionLimit": "Int", "GuidedAnswer": "GuidedAnswer",
        "PhotoCollectionsFilter": "PhotoCollectionsFilter",
        "NewPhotoCollection": "NewPhotoCollection",
        "PhotoCollectionChange": "PhotoCollectionChange",
        "PhotoPickForm": "PhotoPickForm",
        "VoteState": "Boolean?",
        "LegacyTickFlag": "Boolean",
        "Moment": "Instant", "DefaultOff": "Boolean",
        "ListAddition": "ListAddition",
        "FullDate": "LocalDate", "Option<Date>": "String?",
        "LegacyTickDay": "LocalDate",
        "Option<RowId>": "String?",
        "Option<EntryId>": "String?",
        "Option<Reminder>": "ReminderReview?",
        "LegacyRevision": "String",
        "String": "String",
        "Option<String>": "String?",
        "Option<bool>": "Boolean?",
        "ServiceDraft": "ServicePayload",
        "ListForm": "FamilyListForm",
        "EventCreation": "EventCreation",
        "NewTodo": "NewTodo",
        "TodoChange": "TodoChange",
    }
    replies = {
        "PhotoCollections": ("List<PhotoCollection>", "PhotosJson::collections"),
        "PhotoCollectionPage": ("PhotoCollectionPage", "PhotosJson::page"),
        "AddedPhotoCollection": ("SavedRow", "PhotosJson::addedCollection"),
        "AddedPhotoPick": ("SavedRow", "PhotosJson::addedPick"),
        "PhotoVoted": ("PhotoVoted", "PhotosJson::voted"),
        "Contact": ("Contact", "ContactsJson::contactReply"),
        "Contacts": ("List<Contact>", "ContactsJson::contacts"),
        "CsvPreview": ("CsvPreview", "ContactsJson::preview"),
        "CsvImported": ("CsvImported", "ContactsJson::imported"),
        "CsvExported": ("CsvExported", "ContactsJson::exported"),
        "AddedContact": ("SavedRow", "::decodeAddedContact"),
        "DetailFields": ("List<HomeDetail>", "HomeParser::parseDetailFields"),
        "GuidedQuestions": ("List<HomeGuidedQuestion>", "HomeParser::parseGuidedQuestions"),
        "Agenda": ("AgendaData", "TodayJson::parseAgenda"),
        "EntityPage": ("HomeEntityPageData", "{ decodeEntityPage(it, entity, today) }"),
        "PeopleMerged": ("PeopleMerged", "{ PeopleMerged.decode(it, into) }"),
        "Undone": ("Undone", "{ Undone.decode(it, entry) }"),
        "RegistrationPlan": ("RegistrationPlan", "RegistrationPlan.Companion::decode"),
        "AppliancePlan": ("AppliancePlan", "AppliancePlan.Companion::decode"),
        "ServiceDelivery": ("ServiceDelivery", "{ MaintenanceJson.delivery(it, entity) }"),
        "ServiceAcknowledged": ("Boolean", "MaintenanceJson::acknowledged"),
        "ServiceReceipt": ("SavedRow", "SavedRow.Companion::decode"),
        "Done": ("SavedRow", "SavedRow.Companion::decode"),
        "EventAdded": ("EventAdded", "EventAdded.Companion::decode"),
        "AddedTodo": ("SavedRow", "::decodeAddedTodo"),
        "CompletedTodo": ("TodoCompletion", "{ decodeCompletion(it, todo, skip = %s) }"),
    }
    lines = [
        HEADER.rstrip(),
        f"package org.homefellow.app.{package}",
        "",
        *(["import java.time.Instant"] if any(t == "Moment" for op in ops for _, t in op.fields) else []),
        *(["import java.time.LocalDate"] if any(t == "FullDate" for op in ops for _, t in op.fields) else []),
        "import org.homefellow.app.core.CoreOperation",
        *(["import org.homefellow.app.core.EntityPageEdit"] if any(t == "PageEdit" for op in ops for _, t in op.fields) else []),
        *(["import org.homefellow.app.core.CoreEffect"] if any(op.kind == "LocalWrite" for op in ops) else []),
        *(["import org.homefellow.app.core.CoreRead"] if any(op.delivery == "direct" for op in ops) else []),
        *(["import org.homefellow.app.core.CoreSave"] if any(op.delivery == "retry" for op in ops) else []),
        *(["import org.homefellow.app.core.HouseholdTime"] if any(t == "Moment" for op in ops for _, t in op.fields) else []),
        *(["import org.homefellow.app.core.SavedRow"] if any(op.reply in ("Done", "AddedTodo", "AddedContact", "AddedPhotoCollection", "AddedPhotoPick") for op in ops) else []),
        "",
        f"internal object {package.title()}Requests {{",
    ]
    for op in ops:
        if not op.reply:
            continue
        name = camel(op.name)
        enum = name[0].upper() + name[1:]
        result, decode = replies[op.reply]
        if op.name == "set_household":
            decode = "::decodeHouseholdSave"
        if op.name == "add_entity":
            decode = "::decodeNewEntity"
        if op.name == "edit_entity":
            decode = "{ SavedRow.forEntity(it, entity) }"
        if op.name == "add_uses":
            decode = "{ decodeProviderLinks(it, provider) }"
        if op.reply == "CompletedTodo":
            decode %= str(op.name == "skip").lower()
        request = "CoreSave" if op.delivery == "retry" else "CoreEffect" if op.kind == "LocalWrite" else "CoreRead"
        parameters = ", ".join(f"{camel(key)}: {types[ty]}" for key, ty in op.fields)
        if op.reply == "ServiceReceipt":
            model = f"Wire{enum}"
            lines += [
                f"    internal data class {model}(",
                *[f"        val {camel(key)}: {types[ty]}," for key, ty in op.fields],
                "    )", "",
                f"    fun {name}({parameters}): {request}<{result}> {{",
                f"        val input = {model}(" + ", ".join(camel(key) for key, _ in op.fields) + ")",
                f"        return {request}(CoreOperation.{enum}, buildMap {{",
            ]
            for key, ty in op.fields:
                v = f"input.{camel(key)}" + (".fields()" if ty == "ServiceDraft" else "")
                lines.append(f'            {v}?.let {{ put("{key}", it) }}' if types[ty].endswith("?")
                             else f'            put("{key}", {v})')
            lines += ["        }, { input.receipt(it) })", "    }", ""]
            continue
        if op.flat:
            key, ty = op.fields[0]
            encode = "toArgs" if ty in {"ContactsFilter", "CsvImport", "CsvExport", "CardYearForm", "PhotoCollectionsFilter", "PhotoPickForm"} else "fields"
            lines += [
                f"    fun {name}({parameters}): {request}<{result}> =",
                f"        {request}(CoreOperation.{enum}, {camel(key)}.{encode}(), {decode})", "",
            ]
            continue
        lines += [
            f"    fun {name}({parameters}): {request}<{result}> =",
            f"        {request}(CoreOperation.{enum}, buildMap {{",
        ]
        for key, ty in op.fields:
            value = camel(key) + {"PageEdit": ".fields()", "EntityType": ".wire", "Vec<Option<RowId>>": ".toList()", "NewEntity": ".fields()", "ApplianceChoices": ".fields()", "Option<AddedWith>": "?.fields()", "FullDate": ".toString()", "LegacyTickDay": ".toString()", "Option<Reminder>": "?.fields()", "ServiceDraft": ".fields()", "HouseholdChange": ".fields()", "GuidedAnswer": ".fields()", "ListForm": ".fields()", "TodoChange": ".fields()", "ContactChange": ".toArgs()", "NewContact": ".toArgs()", "PhotoCollectionChange": ".toArgs()", "NewPhotoCollection": ".toArgs()", "Vec<String>": ".toList()"}.get(ty, "")
            if ty == "Moment":
                value = f"HouseholdTime.moment({value})"
            if types[ty].endswith("?"):
                lines.append(f'            {value}?.let {{ put("{key}", it) }}')
            else:
                lines.append(f'            put("{key}", {value})')
        lines += [f"        }}, {decode})", ""]
    return "\n".join(lines[:-1] + ["}"]) + "\n"


# A closed subset of serde. Inspect every line so a new attribute, an
# unsupported field or a new Rust type cannot disappear from the checks.
RECORDS = {
    "labels": ["Choice"],
    "due": ["WeekStarts", "Stopped", "DueTodo", "Occurrence"],
    "limits": ["NodeWrites"],
    "family_screen": ["DeviceType", "ScreenCalendar", "DeviceSettings", "NodeSettingsChange", "DeviceSettingsChange"],
    "family_lists": ["ListForm", "Adder", "Item", "ListView", "ListSummary"],
    "chores": ["NewChore", "ChoreChange", "NewReward", "Tick", "Goal", "Chore", "ChoreToday", "ChildChores", "ChoresDay"],
    "repeats": ["Frequency"],
    "repeats/rule": ["Weekday", "RepeatRule"],
    "agenda": ["Whom", "AgendaCalendar", "AgendaItem", "CutShort", "Agenda"],
    "event_view": ["EventView", "Tie", "EventTodo"],
    "sending": ["ShownAs", "LocalCalendar", "CalendarMatch", "CalendarInfo"],
    "calendar/mod": [
        "MatchedBy", "EventMatch", "SkipsWhy", "SkipsNotJudged", "ReadCalendar",
        "ReadOccurrence", "ReadEvent", "ReadPart", "CalendarReading",
    ],
    "events": ["OwnEventChange"],
    "todos": ["Timing", "NewTodo", "TodoChange"],
    "notify": ["Why", "Reminder", "Notification", "NotifyPlan"],
    "today_board": [
        "WidgetSize", "WidgetPlacement", "TodayBoard", "VariantOption", "SizeOption",
        "WidgetSpec", "PresetSpec", "ResolvedTodayBoard",
    ],
    "contacts": ["NewContact", "ContactReview", "ContactChange", "CardYearChange", "ContactsFilter", "CardYear", "Contact"],
    "contacts_csv": [
        "CsvImport", "RowStatus", "CsvColumn", "CsvRow", "CsvCounts", "CsvPreview", "CsvImported",
        "ExportFormat", "CsvExport", "CsvExported",
    ],
    "photos": [
        "NewPhotoCollection", "PhotoReview", "PhotoCollectionChange", "PhotoCollectionsFilter", "NewPhotoPick",
        "PhotoCollection", "PhotoPick", "PhotoCollectionPage",
    ],
    "device/hub": [
        "HubPhotoAlbum", "HubPhoto", "HubPhotoFeed", "HubPhotoPerson", "HubPhotoPeopleReply",
        "HubPhotoSearchQuery", "HubPhotoSearchReply", "HubAskStatus", "HubAskJob",
    ],
    "ask/setting": ["AskChangesMode", "AskChangesPolicy"],
    "ask/proposals": ["ProposalDomain", "ProposalStatus", "ProposalField", "ActionProposal"],
    "ask/chat": ["Speaker", "Ending", "LookedUp", "ChatLine", "ChatAbout", "ChatSummary"],
    "home/appliance": ["CareHistory", "ApplianceChoices", "ApplianceReview"],
    "home/types": [
        "EntityType", "ValueKind", "Household", "HouseholdChange", "KindFields", "NewEntity",
        "NewUse", "AddedWith", "EntityChange", "CustomEdit", "PageEdit",
    ],
    "search": ["Found"],
    "questions": ["WhomChoice", "GuidedNo", "ToAsk", "GuidedAnswer"],
    "who_set": ["SetHow", "SetBy"],
    "home/service": ["ServiceReminder", "ServiceDraft", "ServiceRecord", "ServiceHistory"],
    "home/supplies": ["HouseholdSupply"],
    "birthdays": ["NextBirthday"],
    "home/views": [
        "Shown", "FreeDetail", "OtherName", "Job", "NoteView", "Left", "EntityPage",
        "EntitySummary", "HomeLists", "DetailField",
    ],
}
WEB_TYPES = {
    "String": "d.text", "&'static str": "d.text", "RowId": "d.rowId", "FullDate": "d.fullDate",
    "Date": "d.partial", "EventStart": "d.eventStart", "Length": "d.cycle", "Value": "d.value",
    "u32": "d.uint", "i64": "d.integer", "bool": "d.flag", "LegacyRevision": "d.revision",
    "WallDateTime": "d.wallTime", "EventTime": "d.eventTime",
    "Moment": "d.moment", "EntryId": "d.rowId", "usize": "d.natural", "i32": "d.integer",
    "PhotoPickForm": "d.both(d.shape({ collection: d.rowId }), selection)",
    "DefaultOff": "d.optional(d.nullable(d.flag))",
    "VoteState": "d.optional(d.flag)",
    "CardYearForm": "d.both(cardYearChange, d.shape({ contact: d.rowId, year: d.nonempty }))",
    "EventCreation": "eventCreation", "LegacyTickDay": "d.fullDate",
    "QuestionLimit": "d.optional(d.natural)",
    "LegacyTickFlag": "d.optional(d.flag)", "ListAddition": "listAddition",
    "RepeatProblem": "repeatProblem",
    "u64": "d.natural",
    "BTreeMap<String, Option<String>>": "d.dictionary(d.nullable(d.text))",
    "BTreeMap<&'static str, String>": "d.dictionary(d.text)",
    "BTreeMap<String, serde_json::Value>": "d.dictionary(d.value)",
    "BTreeMap<String, AskChangesMode>": "d.dictionary(askChangesMode)",
    "BTreeMap<String, bool>": "d.dictionary(d.flag)",
    **{name: name[0].lower() + name[1:] for group in RECORDS.values() for name in group},
}


def web_field(record: str, key: str, ty: str, *, input_field=False) -> str:
    if record == "answer_question" and key == "place" and ty == "Option<String>":
        return "d.optional(d.nullable(d.text))"
    wrapper = re.fullmatch(r"(Option|Vec)<(.+)>", ty)
    if wrapper:
        kind, inner = wrapper.groups()
        fn = "arrayOf" if kind == "Vec" else ("optional" if input_field else "nullable")
        return f"d.{fn}({web_field(record, key, inner)})"
    ty = ty.removeprefix("crate::todos::").removeprefix("super::").removeprefix("due::")
    if record == "EntityPage" and ty == "crate::birthdays::NextBirthday":
        return WEB_TYPES["NextBirthday"]
    if record in ("ChatLine", "ChatSummary") and ty == "String" and key == "id":
        return "d.rowId"
    if record == "answer_question" and key == "question" and ty == "String":
        return "d.nonempty"
    if record == "ChatLine" and key == "at" and ty == "String":
        return "d.moment"
    if record == "ActionProposal" and key == "payload" and ty == "Json":
        return "d.object"
    if record == "ActionProposal" and key in ("id", "op") and ty == "String":
        return "d.nonempty"
    if record == "applied" and key == "entry_id" and ty == "String":
        return "d.either(d.rowId, d.oneOf(''))"
    if record in ("Household", "HomeLists") and key in ("people_list", "animals_list", "vehicles_list") and ty == "String":
        return "listState"
    if record == "PersonFields" and key == "birthday" and ty == "Date":
        return "d.birthday"
    if record in ("ReadOccurrence", "ReadEvent", "EventTodo") and ty == "String":
        if key in ("starts", "ends", "original_start", "occurrence"):
            return "d.eventStart"
        if key in ("starts_at", "ends_at", "changed_at", "occurrence_starts"):
            return "d.moment"
    if (record, key) in {("Contact", "verified_on"), ("CardYear", "sent_on"), ("CardYear", "received_on")}:
        return "d.fullDate"
    if record in ("NewPhotoPick", "PhotoCollection") and key == "destination" and ty == "String":
        return "d.revision"
    if record == "PhotoPick" and key == "taken_on":
        return "d.partial"
    if record == "CalendarReading" and ty == "String":
        if key in ("from", "to"):
            return "d.fullDate"
        if key in ("from_at", "to_at"):
            return "d.moment"
    if record == "AgendaItem" and key in ("starts", "ends", "occurrence") and ty == "String":
        return "d.eventStart"
    if ty == "String" and key in ("edit_revision", "revision"):
        return "d.revision"
    if record in ("ServiceRecord", "ServiceDraft") and ty == "String":
        if key == "unit":
            return "unit"
        if key == "on":
            return "d.partial"
        if key == "work":
            return "d.nonempty"
    if (record, key) in {
        ("Choice", "id"), ("HouseholdSupply", "detail"), ("HouseholdSupply", "item"),
        ("restock_supply", "detail"), ("restock_supply", "item"),
    } and ty in ("String", "&'static str"):
        return "d.nonempty"
    return WEB_TYPES[ty]


def snake(word: str) -> str:
    return re.sub(r"(?<!^)([A-Z])", r"_\1", word).lower()


def tagged_enum(body: str, tag: str, declaration: str, *, form=False) -> list[str]:
    """Flat named variants with primitive fields and explicit defaults."""
    lines = [declaration + f"d.variants('{tag}', {{"]
    case = None
    optional = False
    for row in body.splitlines():
        line = row.strip()
        if not line or line.startswith("//") or line == "#[default]":
            continue
        if case is None:
            variant = re.fullmatch(r"([A-Za-z]+)(,| \{)", line)
            if not variant:
                raise ValueError(f"Invalid tagged variant {line}")
            case = snake(variant[1])
            checks = []
        elif line == "#[serde(default)]" and not optional:
            optional = True
            continue
        elif field := re.fullmatch(r"(\w+): ([\w<>]+),", line):
            value = web_field(case, field[1], field[2], input_field=form)
            if optional:
                value = f"d.optional({value})"
            checks.append(f"{field[1]}: {value}")
            optional = False
            continue
        elif line != "}," or optional:
            raise ValueError(f"Unsupported tagged field {line}")
        if line.endswith(","):
            start = f"  {case}: d.closedFields('{tag}', " if form or tag == "answer" else f"  {case}: d.shape("
            fields = "{ " + ", ".join(checks) + " }" if checks else "{}"
            if len(start + fields) + 2 <= 105:
                lines.append(start + fields + "),")
            else:
                lines.extend([start + "{", *(f"    {c}," for c in checks), "  }),"])
            case = None
    if case or len(lines) == 1:
        raise ValueError("Incomplete variant")
    return [*lines, "})"]


def kind_fields(text: str, body: str, declaration: str) -> list[str]:
    """Read the fields! calls that supply the internally tagged entity edits."""
    if '#[serde(default, skip_serializing_if = "Field::is_keep")] pub $field: Field<$ty>' not in text:
        raise ValueError("Unknown fields! representation")
    lines = [declaration + "d.variants('type', {"]
    for line in body.splitlines():
        member = line.strip()
        if not member or member.startswith("//"):
            continue
        variant = re.fullmatch(r"(\w+)\((\w+)\),", member)
        if not variant:
            raise ValueError(f"Unknown entity variant {member}")
        kind, name = variant.groups()
        fields = re.search(r"^fields!\(\n(?: +//.*\n)* +" + name + r" \{\n([\s\S]*?)^    \}\n\);", text, re.M)
        if not fields:
            raise ValueError(f"Unknown fields in {name}")
        lines.append(f"  {snake(kind)}: d.shape({{")
        for column in fields[1].splitlines():
            field = column.strip()
            if not field or field.startswith("//"):
                continue
            parts = re.fullmatch(r"(\w+): (\w+),", field)
            if not parts:
                raise ValueError(f"Unrecognized {name} field {field}")
            key, ty = parts.groups()
            check = web_field(name, key, ty)
            lines.append(f"    {key}: d.optional(d.nullable({check})),")
        lines.append("  }),")
    return [*lines, "})"]


def web_record(text: str, name: str) -> list[str]:
    match = re.search(r"((?:^#\[.*\]\n)*)^pub (enum|struct) " + name + r" \{\n([\s\S]*?)^\}", text, re.M)
    if not match:
        raise ValueError(f"Unreadable Rust record {name}")
    attrs, kind, body = match.groups()
    serial = [a for a in attrs.splitlines() if not a.startswith("#[derive(")]
    declaration = f"export const {WEB_TYPES[name]} = "
    if kind == "enum":
        if serial == ['#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]'] and name == "KindFields":
            return kind_fields(text, body, declaration)
        if serial == ['#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]']:
            return tagged_enum(body, "action", declaration, form=True)
        if serial == ['#[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]']:
            return tagged_enum(body, "answer", declaration)
        if serial == ['#[serde(tag = "state", rename_all = "snake_case")]']:
            return tagged_enum(body, "state", declaration)
        if serial == ['#[serde(tag = "way", rename_all = "snake_case", deny_unknown_fields)]']:
            return tagged_enum(body, "way", declaration)
        if serial not in ([], ['#[serde(rename_all = "snake_case")]']):
            raise ValueError(f"Unsupported enum attributes in {name}")
        values = []
        rename = None
        for line in body.splitlines():
            member = line.strip()
            if not member or member.startswith("//"):
                continue
            if member == "#[default]":
                continue
            if match := re.fullmatch(r'#\[serde\(rename = "([a-z0-9_]+)"\)\]', member):
                if rename is not None:
                    raise ValueError(f"Duplicate rename in {name}")
                rename = match[1]
                continue
            if not re.fullmatch(r"[A-Za-z]+,", member):
                raise ValueError(f"Unexpected variant {member}")
            values.append("'" + (rename or (snake(member[:-1]) if serial else member[:-1])) + "'")
            rename = None
        if not values or rename or len(values) != len(set(values)):
            raise ValueError(f"Invalid variants in {name}")
        joined = declaration + "d.oneOf(" + ", ".join(values) + ")"
        if len(joined) <= 105:
            return [joined]
        return [declaration + "d.oneOf(", *(f"  {v}," for v in values), ")"]
    if serial not in ([], ["#[serde(deny_unknown_fields)]"]):
        raise ValueError(f"Unsupported struct attributes in {name}")
    # rustfmt wraps longer serde attributes. Match only the supported
    # opt-in to "absent keeps, null fails". Unknown directives still fail.
    body = re.sub(
        r'#\[serde\(\s*default,\s*deserialize_with = "crate::edits::present",\s*skip_serializing_if = "Option::is_none"\s*\)\]',
        '#[serde(default, deserialize_with = "crate::edits::present", skip_serializing_if = "Option::is_none")]',
        body,
    )
    shape = []
    base = None
    attribute = None
    for line in body.splitlines():
        member = line.strip()
        if not member or member.startswith("//"):
            continue
        if member.startswith("#[serde(") and not attribute:
            attribute = member
            continue
        field = re.fullmatch(r"pub(?:\(crate\))? (\w+): (.+),", member)
        if not field:
            raise ValueError(f"Unexpected field {name}.{member}")
        key, ty = field.groups()
        if attribute == "#[serde(flatten)]" and not base:
            base = WEB_TYPES[ty]
        elif attribute == '#[serde(default, skip_serializing_if = "Field::is_keep")]':
            field_type = re.fullmatch(r"Field<(.+)>", ty)
            if not field_type:
                raise ValueError(f"Expected Field in {name}.{key}")
            value = web_field(name, key, field_type[1])
            shape.append(f"{key}: d.optional(d.nullable({value})),")
        elif attribute != "#[serde(skip)]":
            skip_none = attribute in (
                '#[serde(default, deserialize_with = "crate::edits::present", skip_serializing_if = "Option::is_none")]',
                '#[serde(skip_serializing_if = "Option::is_none")]',
                '#[serde(default, skip_serializing_if = "Option::is_none")]',
            )
            check = web_field(name, key, ty, input_field=name == "ServiceDraft" or skip_none)
            if (name, key, attribute) == ("CsvImport", "mapping", '#[serde(default, alias = "mapping_override")]'):
                # The client emits the canonical V1 spelling. Rust also decodes its legacy alias.
                attribute = "#[serde(default)]"
            if name == "CustomEdit" and key == "previous_name":
                # An Option in an input value accepts omitted as well as null.
                check = f"d.optional({check})"
            if attribute in (
                '#[serde(default, skip_serializing_if = "std::ops::Not::not")]',
                '#[serde(default, skip_serializing_if = "Vec::is_empty")]',
                '#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]',
            ):
                attribute = "#[serde(default)]"
            if attribute in ('#[serde(skip_serializing_if = "std::ops::Not::not")]', "#[serde(default)]"):
                check = f"d.optional({check})"
            elif attribute and not skip_none:
                raise ValueError(f"Unsupported field attributes in {name}.{key}")
            shape.append(f"{key}: {check},")
        attribute = None
    if not shape or attribute:
        raise ValueError(f"Incomplete record {name}")
    if base:
        return [
            declaration + "d.both(", f"  {base},", "  d.shape({",
            *("    " + field for field in shape), "  }),", ")",
        ]
    if name == "ActionProposal":
        shape.append("edit_fields: d.optional(d.arrayOf(proposalInput)),")
        return [*review_fields(), declaration + "d.shape({", *("  " + field for field in shape), "})"]
    if name in ("NextBirthday", "EntityPage"):
        rule = ("v.turns === null || (v.turns > 0 && v.turns <= 9999)" if name == "NextBirthday"
                else "!v.next_birthday || v.entity_type === 'person'")
        return [
            declaration + "d.refine(", "  d.shape({", *("    " + field for field in shape), "  }),",
            f"  (v) => {rule},", ")",
        ]
    if name == "Shown":
        return [
            declaration + "d.refine(", "  d.shape({", *("    " + field for field in shape), "  }),",
            "  (v) => {",
            "    if (v.value === null) return true",
            "    if (v.value_kind === 'number') return d.integer(v.value)",
            "    if (v.value_kind === 'yes_no') return d.flag(v.value)",
            "    return d.text(v.value)",
            "  },", ")",
        ]
    if name in ("ServiceDraft", "ServiceRecord"):
        empty = "undefined" if name == "ServiceDraft" else "null"
        return [
            declaration + "d.refine(", "  d.shape({", *("    " + field for field in shape), "  }),",
            f"  (v) => (v.odometer === {empty}) === (v.unit === {empty}),", ")",
        ]
    return [declaration + "d.shape({", *("  " + field for field in shape), "})"]


def review_fields() -> list[str]:
    """The proposal serializer adds the pending card's actual editor choices."""
    text = (ROOT / "crates/core/src/ask/proposals/review.rs").read_text()
    declarations = re.findall(r'\binput\("([a-z0-9_]+)", "[^"]+", "([a-z_]+)"\)', text)
    if not declarations or len(declarations) != len(re.findall(r'(?<!fn )\binput\(', text)):
        raise ValueError("Unknown Ask editor input")
    if 's.serialize_field("edit_fields", &self.fields())?' not in text:
        raise ValueError("Review the Ask reply format")
    fields = {}
    for key, kind in declarations:
        if fields.setdefault(key, kind) != kind:
            raise ValueError(f"Inconsistent Ask input for {key}")
    def field_shape(key: str, kind: str) -> str:
        extra = ", last_day: d.optional(d.fullDate)" if key == "ends" else ""
        return f"  {key}: d.shape({{ label: d.nonempty, kind: d.oneOf('{kind}'){extra} }}),"

    return [
        "export const proposalInputKey = d.oneOf(", *(f"  '{key}'," for key in fields), ")",
        "export const proposalInput = d.variants('key', {",
        *(field_shape(key, kind) for key, kind in fields.items()),
        "})",
    ]


def web_records(doc) -> str:
    from browser import repeat_problem
    schema = (ROOT / "crates/core/src/schema.rs").read_text()
    states = re.search(r'const LIST_STATE: &\[&str\] = &\[("[a-z_]+"(?:, "[a-z_]+")*)\];', schema)
    if not states:
        raise ValueError("Unknown household list states")
    words = states[1].replace('"', "'")
    lines = [
        "// Generated from crates/core by scripts/contracts/clients.py --write.",
        "import * as d from '../decode'", "", "export const unit = d.oneOf('km', 'mi')",
        f"export const listState = d.oneOf({words})",
    ]
    lines.extend(repeat_problem(doc))
    for module, names in RECORDS.items():
        text = (ROOT / f"crates/core/src/{module}.rs").read_text()
        lines.extend(["", f"// {module}.rs"])
        for name in names:
            lines.extend(web_record(text, name))
    return "\n".join(lines) + "\n"


def grouped() -> str:
    """The browser may batch only the operation names accepted by Step::read."""
    body = (APP / "web/src/edits.rs").read_text()
    names = re.search(r'if !matches!\(\s*step\.op\.as_str\(\),\s*("[a-z_]+"(?:\s*\|\s*"[a-z_]+")*)\s*\)', body)
    if not names:
        raise ValueError("Unrecognized browser edit group")
    items = re.findall(r'"([a-z_]+)"', names[1])
    return (
        "// Generated from apps/web/src/edits.rs by scripts/contracts/clients.py --write.\n"
        "import type { IndividualSave } from './operations'\n\n"
        "export const grouped = [\n"
        + "".join(f"  '{op}',\n" for op in items)
        + "] as const satisfies readonly IndividualSave[]\n"
    )


def web_commands(ops: list[Operation]) -> str:
    replies = {
        "PeopleMerged": "merged",
        "Undone": "d.shape({ entry: d.rowId, undoes: d.rowId })",
        # Planning replies have no client-specific refinement. Keep the
        # entire graph, including new nested fields, in the Rust boundary.
        "RegistrationPlan": "wire.plan_registration.reply",
        "AppliancePlan": "wire.plan_appliance.reply",
        "ServiceDelivery": "serviceDelivery",
        "ServiceAcknowledged": "d.shape({ acknowledged: d.yes })",
        "ServiceReceipt": "serviceReceipt", "Done": "saved", "CompletedTodo": "completed",
        "Contact": "d.shape({ contact })",
        "PhotoCollections": "d.shape({ collections: d.arrayOf(photoCollection) })",
        "PhotoCollectionPage": "photoCollectionPage",
        "AddedPhotoCollection": "createdCollection",
        "AddedPhotoPick": "d.refine(d.both(saved, d.shape({ pick: d.rowId })), (v) => v.pick === v.id)",
        "PhotoVoted": "d.both(saved, d.shape({ voted: d.flag }))",
        "Contacts": "d.shape({ contacts: d.arrayOf(contact) })",
        "CsvPreview": "d.shape({ preview: csvPreview })",
        "CsvImported": "csvImported",
        "CsvExported": "csvExported",
        "AddedContact": "d.refine(d.both(saved, d.shape({ contact: d.rowId })), (v) => v.id === v.contact)",
        "EventAdded": "eventAdded",
        "AddedTodo": "d.refine(d.both(saved, d.shape({ todo: d.rowId })), (v) => v.id === v.todo)",
        "Agenda": "d.shape({ agenda })",
        "EntityPage": "d.shape({ page: entityPage })",
        "DetailFields": "d.shape({ details: d.arrayOf(detailField) })",
        "GuidedQuestions": "d.shape({ questions: d.arrayOf(guidedQuestion) })",
    }
    lines = [
        HEADER.rstrip(), "import * as d from '../decode'",
        "import {",
        *[f"  {key}," for key in (
            "addedWith", "agenda", "applianceChoices", "cardYearChange", "contact", "contactChange", "contactsFilter",
            "csvExport", "csvExported", "csvImport", "csvImported", "csvPreview",
            "detailField", "dueTodo", "entityPage", "entityType", "guidedAnswer", "householdChange", "listForm", "newContact", "newEntity",
            "newPhotoCollection", "newTodo", "pageEdit", "photoCollection", "photoCollectionChange",
            "photoCollectionPage", "photoCollectionsFilter", "reminder", "serviceDraft", "todoChange",
        )],
        "} from './records'",
        "import { wire } from './wire'",
        "import { serviceDelivery } from './serviceDelivery'",
        "import { serviceReceipt } from './serviceReceipt'",
        "import { eventAdded, eventCreation } from './events'",
        "import { listAddition } from './listAddition'",
        "import { guidedQuestion } from './questions'",
        "import { selection } from './selectedPhotos'",
        "", "export const saved = d.shape({ id: d.rowId, entry: d.nullable(d.rowId), repeated: d.optional(d.flag) })",
        "const createdCollection = d.refine(",
        "  d.both(saved, d.shape({ collection: d.rowId })),",
        "  (v) => v.collection === v.id,",
        ")",
        "export const householdSaved = d.shape({",
        "  id: d.oneOf('household'),",
        "  entry: d.nullable(d.rowId),",
        "  repeated: d.optional(d.flag),",
        "})",
        "export const questionSaved = d.either(saved, householdSaved)",
        "const merged = d.both(saved, d.shape({ entry: d.rowId, merged_access: d.optional(d.revision) }))",
        "const completed = d.both(saved, d.shape({ next: d.nullable(dueTodo) }))",
        "const ticked = d.refine(d.both(completed, d.shape({ tick: d.rowId })), (v) => v.tick === v.id)",
        "", "export const generatedOperations = {",
    ]
    for op in ops:
        if not op.reply:
            continue
        write = str(op.delivery == "retry" or op.kind == "LocalWrite").lower()
        lines.extend([f"  {op.name}: {{", f"    write: {write},"])
        if op.flat:
            lines.append(f"    args: {WEB_TYPES[op.fields[0][1]]},")
        else:
            lines.append("    args: d.shape({")
            for key, ty in op.fields:
                check = web_field(op.name, key, ty, input_field=True)
                lines.append(f"      {key}: {check},")
            lines.append("    }),")
        reply = "ticked" if op.name == "tick" else replies[op.reply]
        if op.name == "set_household":
            reply = "householdSaved"
        if op.name == "add_entity":
            reply = "d.refine(saved, (r) => r.entry !== null)"
        if op.name == "answer_question":
            reply = "questionSaved"
        lines.extend([f"    reply: {reply},", "  },"])
    return "\n".join(lines + ["} as const"]) + "\n"


def swift_view_bypass(source: str) -> bool:
    return bool(re.search(
        r"\b(?:CoreOperation|JSONSerialization)\b"
        r"|\b(?:Command|CoreRequest)\s*\("
        r"|\.\s*(?:runCommand|rawCommand)\s*\(",
        source,
    ))


def swift_bypasses(ops: list[Operation]) -> list[Path]:
    builders = "|".join(camel(op.name) for op in ops if op.reply)
    raw = re.compile(r"\bCommand\(\s*\.(?:" + builders + r")\b")
    sources = [APP / "ios" / name for name in ("App", "Core", "Screens")]
    sources.append(APP / "apple/Sources")
    sources.extend(APP / "macos" / name for name in ("App", "Screens"))
    return [
        path.relative_to(ROOT)
        for base in sources for path in base.rglob("*.swift")
        if path.name != "CoreOperation.swift" and (
            raw.search(source := path.read_text())
            or ("Screens" in path.parts
                and not path.name.endswith(("Tests.swift", "Preview.swift"))
                and swift_view_bypass(source))
        )
    ]


def compose_bypass(source: str) -> bool:
    """Keep the operation table, request construction and JSON in non-view adapters."""
    if not re.search(r"@(?:androidx\.compose\.runtime\.)?Composable\b", source):
        return False
    return bool(re.search(
        r"\b(?:CoreOperation|JSONObject|JSONArray)\b"
        r"|\b(?:CoreRead|CoreSave|CoreEffect)\s*(?:<[^>]+>)?\s*\(",
        source,
    ))


def coordinator_bypass(path: Path, source: str) -> bool:
    """A coordinator can send a prepared request but should not build the transport payload."""
    if path.as_posix() not in {
        "HomeModel.kt", "HomePresentation.kt", "MainActivity.kt", "screen/ScreenModel.kt",
        "setup/SetupActions.kt", "setup/PairingActions.kt", "setup/DeviceKind.kt",
        "notify/ReminderAccess.kt", "notify/ReminderLink.kt", "notify/ReminderWorker.kt", "notify/SyncWorker.kt",
    }:
        return False
    return bool(re.search(
        r"\b(?:CoreOperation|JSONObject|JSONArray)\b|\.\s*call\s*\("
        r"|\bMap\s*<\s*String\s*,\s*Any\??\s*>",
        source,
    ))


def raw_kotlin_call(path: Path, source: str) -> bool:
    """Keep delivery in Core. Include bare calls in an extension of Core."""
    if path.as_posix() in {"core/Core.kt", "core/CoreRequest.kt"}:
        return False
    # The compiler also requires opt-in, even for an alias or a callable reference.
    if re.search(r"\bRawCoreTransport\b", source):
        return True
    return bool(re.search(r"\bcall\s*\(", source) and re.search(r"\b(?:core|Core|CoreOperation)\b", source))


def kotlin_bypasses(ops: list[Operation]) -> list[Path]:
    base = APP / "android/app/src/main/java/org/homefellow/app"
    names = [camel(op.name) for op in ops if op.reply]
    cases = "|".join(name[0].upper() + name[1:] for name in names)
    packages = {kotlin_package(op) for op in ops if op.reply}
    generated = {base / package / (package.title() + "Requests.kt") for package in packages}
    # The generated exhaustive decoder switches on opcodes without issuing requests.
    # Byte-for-byte verification of it runs above the feature checks.
    generated.add(base / "core/WireModels.kt")
    raw = re.compile(r"\bCoreOperation\.(?:" + cases + r")\b")
    return [
        path.relative_to(ROOT) for path in base.rglob("*.kt")
        if path not in generated
        and (raw.search(source := path.read_text()) or compose_bypass(source)
             or raw_kotlin_call(path.relative_to(base), source)
             or coordinator_bypass(path.relative_to(base), source))
    ]


def unchecked_web_cast(text: str) -> bool:
    """Reject type assertions that discard the browser's decoded field types."""
    return bool(re.search(r"\bas\s+(?:Fields|any|unknown|Record)\b", text))


def unchecked_web_view(text: str) -> bool:
    """Keep typed replies through the command adapter, fixtures and views."""
    return bool(re.search(r"\bFields\b|[:<,]\s*any\b", text))


def web_bypasses(ops: list[Operation]) -> list[Path]:
    names = "|".join(op.name for op in ops if op.reply and op.delivery == "retry")
    raw = re.compile(r"""['"](?:%s)['"]""" % names)
    base = APP / "web/ui"
    allowed = {"contracts/operations.ts", "contracts/grouped.ts", "store.ts"}
    actions = {
        "householdActions.ts": {"set_household"},
        "labStore.ts": {"add_list_items", "tick_chore"},  # fresh example households only
        "pageEdits.ts": {"edit_entity", "merge_people"},
        "undoActions.ts": {"undo", "undo_on_screen"},
        "questionActions.ts": {"answer_question"},
        "additionActions.ts": {"add_entity", "add_uses"},
        "setupMembers.ts": {"add_entity"},  # initial admission, before a device view exists
        # Private fixture builders use the validated client and real saves.
        **{path: {"add_entity"} for path in ("previewRoutes.ts", "riveras.ts", "scale.ts", "untagged.ts", "ask/speed.ts")},
        "listActions.ts": {
            "save_list", "remove_list", "add_list_items", "tick_list_item",
            "edit_list_item", "remove_list_item", "clear_ticked",
        },
        "deviceSave.ts": {"add_list_items"},  # observe the receipt for screen Undo

        "contactActions.ts": {"add_contact", "change_contact", "remove_contact", "set_card_year"},
        "contactImport.ts": {"contacts_import_csv"},
        "photoActions.ts": {
            "add_photo_collection", "change_photo_collection", "remove_photo_collection",
            "remove_photo_pick", "toggle_photo_vote",
        },
        "photoImport.ts": {"add_photo_collection", "add_photo_pick"},
        "photoSeed.ts": {"add_photo_collection", "add_photo_pick", "toggle_photo_vote"},
        "core.ts": {"add_photo_pick"},  # stage a selected proof for the WASI command
        "choreActions.ts": {"tick_chore", "take_back_star", "give_reward"},
        "todoActions.ts": {"add_todo", "change_todo", "remove_todo", "tick", "skip"},
        "deviceAlerts.ts": {"skip"},  # The browser action ID sent back by the OS.
        "contracts/edits.ts": {"undo", "add_entity", "add_todo", "add_event", "add_photo_pick", "add_photo_collection"},
        "eventActions.ts": {"add_event"},
        "calendarSource.ts": {"add_event"},  # observe committed writes only
        "maintenance.ts": {"save_service", "remove_service", "restock_supply"},
    }
    # Only the checked adapter can open the low-level V1 transport.
    direct = re.compile(
        r"""\b(?:import|export)\s+(?:\*[^;{}]*|\{[^}]*\bopen\b[^}]*\})\s*"""
        r"""from\s*['"](?:\.{1,2}/)+core(?:\.ts)?['"]"""
    )
    bypasses = []
    for path in base.rglob("*"):
        if path.suffix not in (".ts", ".tsx", ".js"):
            continue
        name = str(path.relative_to(base))
        text = path.read_text()
        raw_names = {m[0][1:-1] for m in raw.finditer(text)}
        if (
            unchecked_web_cast(text)
            or (path.suffix in (".ts", ".tsx") and unchecked_web_view(text))
            or (name not in allowed and raw_names - actions.get(name, set()))
            or (name != "client.ts" and direct.search(text))
        ):
            bypasses.append(path.relative_to(ROOT))
    return bypasses


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from wire import load, verify
    from wire_clients import outputs
    manifest = load()
    ops = catalog(manifest)
    files = {
        APP / "web/ui/contracts/records.ts": web_records(manifest),
        APP / "web/ui/contracts/generated.ts": web_commands(ops),
        APP / "web/ui/contracts/grouped.ts": grouped(),
        APP / "ios/Core/SyncSignals.swift": native_sync(swift=True),
        APP / "android/app/src/main/java/org/homefellow/app/core/SyncSignals.kt": native_sync(swift=False),
        APP / "ios/Core/CoreOperation.swift": swift(ops),
        APP / "android/app/src/main/java/org/homefellow/app/core/CoreOperation.kt": kotlin(ops),
    }
    for package in sorted({kotlin_package(op) for op in ops if op.reply}):
        folder = APP / "android/app/src/main/java/org/homefellow/app" / package
        owned = [op for op in ops if op.reply and kotlin_package(op) == package]
        files[folder / (package.title() + "Requests.kt")] = kotlin_requests(owned, package)
    if args.write:
        from inventory import INDEX, operations, render
        index = operations(files, manifest)
        verify(manifest, index)
        files[INDEX] = render(index)
    else:
        verify(manifest)
    files.update(outputs(manifest, files if args.write else None))
    stale = []
    for path, output in files.items():
        if args.write:
            path.write_text(output)
        elif not path.is_file() or path.read_bytes() != output.encode():
            stale.append(path.relative_to(ROOT))
    if stale:
        print("Stale generated clients. Run python3 scripts/contracts/clients.py --write", file=sys.stderr)
        for path in stale:
            print(path, file=sys.stderr)
        return 1
    bypasses = swift_bypasses(ops) + kotlin_bypasses(ops) + web_bypasses(ops)
    if bypasses:
        for path in bypasses:
            print(f"{path} bypasses a typed request", file=sys.stderr)
        return 1
    print(f"Checked {len(ops)} V1 operation names and their generated adapters.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

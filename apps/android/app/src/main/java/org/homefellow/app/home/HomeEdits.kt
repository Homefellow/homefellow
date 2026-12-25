package org.homefellow.app.home

import java.io.File
import org.homefellow.app.DeviceAccess
import org.homefellow.app.core.revisionField
import org.homefellow.app.core.unreadable
import org.json.JSONObject
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.EntityPageEdit
import org.homefellow.app.core.SavedRow

/** Only a merge of my own page may move its receipt to the next personal screen. */
internal data class PeopleMerged(val entry: String, private val mergedAccess: String?) {
    fun canOffer(before: DeviceAccess, from: String, into: String, now: DeviceAccess): Boolean {
        if (!before.personal || before.role != "adult") return false
        if (before.personId != from) return before == now
        return mergedAccess != null && before.revision != mergedAccess &&
            before.copy(personId = into, revision = mergedAccess) == now
    }

    companion object {
        fun decode(reply: JSONObject, into: String): PeopleMerged {
            val saved = SavedRow.forEntity(reply, into)
            val access = if (reply.has("merged_access")) reply.revisionField("merged_access") else null
            return PeopleMerged(saved.entry ?: unreadable("entry"), access.takeUnless { saved.repeated })
        }
    }
}

/** Prepare one immutable delivery. The coordinator owns saving, refreshing and retrying. */
internal object HomeEdits {
    private fun row(operation: CoreOperation, fields: Map<String, Any?>): CoreSave<SavedRow> =
        CoreSave(operation, fields, SavedRow.Companion::decode)

    private fun forEntity(operation: CoreOperation, fields: Map<String, Any?>, entity: String) =
        CoreSave(operation, fields, { SavedRow.forEntity(it, entity) })

    private fun edit(entity: String, edit: EntityPageEdit) = HomeRequests.editEntity(entity, edit)

    fun delete(entity: String) = row(CoreOperation.DeleteEntity, mapOf("entity" to entity))

    fun bringBack(entity: String) = row(CoreOperation.BringBack, mapOf("entity" to entity))

    fun markGone(entity: String, on: String, why: String?) = row(CoreOperation.MarkGone, buildMap {
        put("entity", entity)
        on.trim().takeIf { it.isNotEmpty() }?.let { put("on", it) }
        why?.takeIf { it.isNotBlank() }?.let { put("why", it) }
    })

    fun picture(entity: String, picture: String?) =
        forEntity(CoreOperation.ChangeEntity, BundledFaces.pictureChange(entity, picture), entity)

    fun photo(entity: String, file: File, revision: String? = null) =
        forEntity(CoreOperation.SetPhoto, buildMap {
            put("entity", entity)
            put("path", file.absolutePath)
            revision?.let { put("revision", it) }
        }, entity)

    fun colour(entity: String, colour: String) =
        forEntity(CoreOperation.SetColour, mapOf("entity" to entity, "colour" to colour), entity)

    fun link(entity: String, provider: String, job: String) =
        row(CoreOperation.AddUse, mapOf("entity" to entity, "provider" to provider, "job" to job))

    /** A null entry here means the whole household. */
    fun linkAll(provider: String, entities: List<String?>, job: String) =
        HomeRequests.addUses(provider, job, entities)

    fun unlink(id: String) = row(CoreOperation.RemoveUse, mapOf("row" to id))

    fun note(entity: String, existing: HomeNote?, on: String, text: String, isPrivate: Boolean): CoreSave<SavedRow> {
        val fields = mapOf("on" to on, "text" to text, "private" to isPrivate)
        return if (existing == null) row(CoreOperation.AddNote, fields + ("entity" to entity))
        else row(CoreOperation.ChangeNote, fields + existing.editFields())
    }

    fun notePrivacy(note: HomeNote, isPrivate: Boolean) =
        row(CoreOperation.ChangeNote, note.editFields() + ("private" to isPrivate))

    fun removeNote(note: HomeNote) = row(CoreOperation.RemoveNote, note.editFields())

    fun custom(entity: String, revision: String, previous: HomeFreeDetail?, name: String, value: String?) =
        edit(entity, EntityPageEdit(revision, custom = if (value == null) {
            mapOf("name" to requireNotNull(previous).name, "value" to null)
        } else {
            freeDetailFields(name, value, previous)
        }))

    /** A missing answer, no and an empty typed detail have different meanings in the store. */
    fun detail(
        entity: String, revision: String, type: HomeEntityType, detail: HomeDetail,
        text: String, answer: Boolean?, clear: Boolean,
    ): CoreSave<SavedRow> {
        val column = HomeDetailRules.isColumn(detail.id, type)
        val value: Any? = when {
            clear -> null
            detail.valueKind == "yes_no" -> requireNotNull(answer)
            !column && text.isEmpty() -> null
            detail.id == "panel_count" && EnergyField.invalidCount(text) ->
                throw IllegalArgumentException("Enter a whole number of panels greater than zero.")
            detail.valueKind == "number" -> detailNumber(text)
                ?: throw IllegalArgumentException("Please enter a whole number.")
            else -> text.ifEmpty { null }
        }
        val payload = if (column) {
            val fields = mapOf("type" to type.wire, detail.id to value)
            EntityPageEdit(revision, change = mapOf("fields" to fields))
        } else {
            EntityPageEdit(revision, details = mapOf(detail.id to value))
        }
        return edit(entity, payload)
    }

    /** Fields are addressed by the core's detail catalog. Only changed answers enter this edit. */
    fun page(
        page: HomeEntityPageData, name: String, values: EntityEditDraft,
        drawing: VehicleBodyStyle?, colour: String?,
        addNames: List<String>, removeNames: Set<String>,
    ): CoreSave<SavedRow> {
        val type = page.entityType
        val plan = values.plan(type)
        val change = buildMap<String, Any?> {
            if (name != page.name) put("name", name)
            EditPlan.drawing(page.picture, drawing)?.let { put("picture", it) }
            if (plan.fields.isNotEmpty()) put("fields", mapOf("type" to type.wire) + plan.fields)
        }
        return edit(page.id, EntityPageEdit(
            revision = page.editRevision.orEmpty(),
            change = change,
            details = plan.setTyped + plan.removeTyped.associateWith { null },
            changeColour = type.supportsColour && colour != page.detailText("colour"),
            colour = colour,
            addNames = addNames.toList(),
            removeNames = removeNames.sorted(),
        ))
    }
}

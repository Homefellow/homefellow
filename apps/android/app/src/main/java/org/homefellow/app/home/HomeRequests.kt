// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.
package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.EntityPageEdit
import org.homefellow.app.core.CoreEffect
import org.homefellow.app.core.CoreRead
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow

internal object HomeRequests {
    fun setHousehold(change: HouseholdChange): CoreSave<SavedRow> =
        CoreSave(CoreOperation.SetHousehold, buildMap {
            put("change", change.fields())
        }, ::decodeHouseholdSave)

    fun planRegistration(today: LocalDate, expires: String?): CoreRead<RegistrationPlan> =
        CoreRead(CoreOperation.PlanRegistration, buildMap {
            put("today", today.toString())
            expires?.let { put("expires", it) }
        }, RegistrationPlan.Companion::decode)

    fun planAppliance(entity: NewEntity, with: AddedWith?, choices: ApplianceChoices): CoreRead<AppliancePlan> =
        CoreRead(CoreOperation.PlanAppliance, buildMap {
            put("entity", entity.fields())
            with?.fields()?.let { put("with", it) }
            put("choices", choices.fields())
        }, AppliancePlan.Companion::decode)

    fun addEntity(entity: NewEntity, with: AddedWith?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddEntity, buildMap {
            put("entity", entity.fields())
            with?.fields()?.let { put("with", it) }
        }, ::decodeNewEntity)

    fun editEntity(entity: String, edit: EntityPageEdit): CoreSave<SavedRow> =
        CoreSave(CoreOperation.EditEntity, buildMap {
            put("entity", entity)
            put("edit", edit.fields())
        }, { SavedRow.forEntity(it, entity) })

    fun mergePeople(from: String, into: String): CoreSave<PeopleMerged> =
        CoreSave(CoreOperation.MergePeople, buildMap {
            put("from", from)
            put("into", into)
        }, { PeopleMerged.decode(it, into) })

    fun addUses(provider: String, job: String, entities: List<String?>): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AddUses, buildMap {
            put("provider", provider)
            put("job", job)
            put("entities", entities.toList())
        }, { decodeProviderLinks(it, provider) })

    fun serviceDelivery(entity: String): CoreRead<ServiceDelivery> =
        CoreRead(CoreOperation.ServiceDelivery, buildMap {
            put("entity", entity)
        }, { MaintenanceJson.delivery(it, entity) })

    fun acknowledgeService(entity: String, delivery: String): CoreEffect<Boolean> =
        CoreEffect(CoreOperation.AcknowledgeService, buildMap {
            put("entity", entity)
            put("delivery", delivery)
        }, MaintenanceJson::acknowledged)

    internal data class WireSaveService(
        val entity: String,
        val service: ServicePayload,
        val revision: String?,
        val trackDelivery: Boolean?,
    )

    fun saveService(entity: String, service: ServicePayload, revision: String?, trackDelivery: Boolean?): CoreSave<SavedRow> {
        val input = WireSaveService(entity, service, revision, trackDelivery)
        return CoreSave(CoreOperation.SaveService, buildMap {
            put("entity", input.entity)
            put("service", input.service.fields())
            input.revision?.let { put("revision", it) }
            input.trackDelivery?.let { put("track_delivery", it) }
        }, { input.receipt(it) })
    }

    fun restockSupply(entity: String, list: String, detail: String, item: String): CoreSave<SavedRow> =
        CoreSave(CoreOperation.RestockSupply, buildMap {
            put("entity", entity)
            put("list", list)
            put("detail", detail)
            put("item", item)
        }, SavedRow.Companion::decode)

    internal data class WireRemoveService(
        val revision: String,
        val service: String,
    )

    fun removeService(revision: String, service: String): CoreSave<SavedRow> {
        val input = WireRemoveService(revision, service)
        return CoreSave(CoreOperation.RemoveService, buildMap {
            put("revision", input.revision)
            put("service", input.service)
        }, { input.receipt(it) })
    }

    fun entityPage(entity: String, today: LocalDate): CoreRead<HomeEntityPageData> =
        CoreRead(CoreOperation.EntityPage, buildMap {
            put("entity", entity)
            put("today", today.toString())
        }, { decodeEntityPage(it, entity, today) })

    fun detailsFor(type: HomeEntityType, kind: String?): CoreRead<List<HomeDetail>> =
        CoreRead(CoreOperation.DetailsFor, buildMap {
            put("type", type.wire)
            kind?.let { put("kind", it) }
        }, HomeParser::parseDetailFields)

    fun guidedQuestions(limit: Int): CoreRead<List<HomeGuidedQuestion>> =
        CoreRead(CoreOperation.GuidedQuestions, buildMap {
            put("limit", limit)
        }, HomeParser::parseGuidedQuestions)

    fun answerQuestion(question: String, answer: GuidedAnswer, place: String?, revision: String?): CoreSave<SavedRow> =
        CoreSave(CoreOperation.AnswerQuestion, buildMap {
            put("question", question)
            put("answer", answer.fields())
            place?.let { put("place", it) }
            revision?.let { put("revision", it) }
        }, SavedRow.Companion::decode)
}

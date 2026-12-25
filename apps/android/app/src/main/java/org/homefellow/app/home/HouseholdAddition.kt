package org.homefellow.app.home

import java.time.LocalDate
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.unreadable
import org.json.JSONObject

/** Only these constructors name columns. Unknown answers are omitted. The
 * same person, pet and vehicle shapes are used during first admission. */
internal class NewEntity private constructor(
    private val name: String,
    private val picture: String?,
    private val type: HomeEntityType,
    private val columns: Map<String, Any>,
) {
    fun fields() = buildMap<String, Any> {
        put("name", name.trim())
        picture?.let { put("picture", it) }
        put("fields", columns + ("type" to type.wire))
    }

    companion object {
        private fun MutableMap<String, Any>.text(key: String, input: String?) {
            input?.trim()?.takeIf(String::isNotEmpty)?.let { put(key, it) }
        }

        fun person(name: String, face: String?, role: String?, livesHere: Boolean, birthday: String? = null, phone: String? = null) =
            NewEntity(name, face, HomeEntityType.Person, buildMap {
                put("lives_here", livesHere)
                text("role", role)
                text("birthday", birthday)
                text("phone", phone)
            })

        fun animal(name: String, face: String?, kind: String?, breed: String? = null, born: String? = null) =
            NewEntity(name, face, HomeEntityType.Animal, buildMap {
                text("kind", kind)
                text("breed", breed)
                text("born", born)
            })

        fun vehicle(
            name: String, face: String?, kind: String?, make: String? = null, model: String? = null, year: Int? = null,
            plate: String? = null, vin: String? = null, registration: String? = null,
        ) = NewEntity(name, face, HomeEntityType.Vehicle, buildMap {
            text("kind", kind)
            text("make", make)
            text("model", model)
            year?.let { put("year", it) }
            text("plate", plate?.uppercase())
            text("vin", vin)
            text("registration_expires", registration)
        })

        fun provider(name: String, job: String, phone: String, email: String, address: String, website: String, account: String) =
            NewEntity(name, null, HomeEntityType.Provider, buildMap {
                put("does", job)
                text("phone", phone)
                text("email", email)
                text("address", address)
                text("website", website)
                text("account", account)
            })

        fun appliance(name: String, kind: String, make: String, model: String, serial: String, location: String) =
            NewEntity(name, null, HomeEntityType.Appliance, buildMap {
                put("kind", kind)
                text("make", make)
                text("model", model)
                text("serial", serial)
                text("location", location.lowercase())
            })
    }
}

/** Typed detail IDs come from the form that offered them. Keep the V1
 * extension dictionary at this boundary. Hidden fields cannot leak across a kind change. */
internal class AddedWith private constructor(private val extras: Map<String, Any>) {
    fun fields() = extras.takeIf { it.isNotEmpty() }

    companion object {
        fun provider(job: String, focus: String?, subjects: List<String?>) =
            AddedWith(HelperKinds.providerExtras(job, focus, subjects))

        fun details(offered: List<HomeDetail>, answers: Map<String, String>): AddedWith {
            val details = buildMap<String, Any> {
                for (detail in offered) {
                    val answer = answers[detail.id]?.trim()?.takeIf { it.isNotEmpty() } ?: continue
                    val value: Any = when (detail.valueKind) {
                        "yes_no" -> answer.toBooleanStrictOrNull() ?: unreadable(detail.id)
                        "number" -> detailNumber(answer) ?: unreadable(detail.id)
                        "choice" -> answer.takeIf { id -> detail.choices.any { it.id == id } } ?: unreadable(detail.id)
                        else -> answer
                    }
                    put(detail.id, value)
                }
            }
            return AddedWith(if (details.isEmpty()) emptyMap() else mapOf("details" to details))
        }

        fun appliance(input: ApplianceInput, reviewed: ReviewedAppliance? = null) = AddedWith(buildMap {
            put("id", input.id)
            val details = input.form.details()
            if (details.isNotEmpty()) put("details", details)
            if (reviewed != null) {
                require(reviewed.input == input)
                put("appliance", mapOf("choices" to input.choices.fields(), "revision" to reviewed.plan.revision))
                if (reviewed.reminders.isNotEmpty()) put("todos", reviewed.reminders.map { it.todo() })
            }
        })
    }
}

internal fun decodeNewEntity(reply: JSONObject): SavedRow =
    SavedRow.decode(reply).also { if (it.id == "household" || it.entry == null) unreadable("entity") }

internal fun decodeProviderLinks(reply: JSONObject, provider: String): SavedRow =
    SavedRow.decode(reply).also { if (it.id != provider) unreadable("provider") }

/** The editor can retry an uncertain save. Changed fields and a change of
 * person always get a new token, even if the same sheet remains visible. */
internal class AdditionDelivery {
    private var previous: CoreSave<SavedRow>? = null
    private var access: String? = null
    var token = java.util.UUID.randomUUID().toString().replace("-", "")
        private set

    fun prepare(next: CoreSave<SavedRow>, revision: String?): CoreSave<SavedRow> {
        val pending = previous
        if (pending != null) {
            if (access == revision && pending.operation == next.operation && pending.fields == next.fields) return pending
            token = next.token
        }
        access = revision
        return next.withToken(token).also { previous = it }
    }
}

/** The typed save and the feedback it earns. No success, reminder prompt
 * or navigation before a matching receipt arrives. */
internal class HouseholdAddition(
    val request: CoreSave<SavedRow>,
    private val message: String,
    private val area: HouseholdArea?,
    private val alsoIn: HouseholdArea? = null,
    val dated: Boolean = false,
) {
    fun receipt(row: SavedRow) = SavedAddition(row, message, area, alsoIn)

    companion object {
        fun form(
            type: HomeEntityType, name: String, kind: String?, livesHere: Boolean, face: String?,
            offered: List<HomeDetail>, answers: Map<String, String>,
        ): HouseholdAddition {
            val entity = when (type) {
                HomeEntityType.Person -> NewEntity.person(name, face, kind, livesHere, answers["birthday"], answers["phone"])
                HomeEntityType.Animal -> NewEntity.animal(name, face, kind, answers["breed"], answers["born"])
                else -> unreadable("type")
            }
            val extra = AddedWith.details(offered, answers)
            return HouseholdAddition(HomeRequests.addEntity(entity, extra), "Added", HouseholdArea.Pets.takeIf { type == HomeEntityType.Animal })
        }

        fun vehicle(
            name: String, picture: String, kind: String, make: String, model: String, year: Int?, plate: String,
            vin: String?, registration: String?,
        ): HouseholdAddition {
            val entity = NewEntity.vehicle(name, picture, kind, make, model, year, plate, vin, registration)
            // The core adds the registration renewal to this same journal entry.
            return HouseholdAddition(
                HomeRequests.addEntity(entity, null), HomeWords.addedNote(name, HomeEntityType.Vehicle, kind),
                HouseholdArea.Vehicles, dated = !registration.isNullOrBlank(),
            )
        }

        fun provider(
            name: String, job: String, phone: String, email: String, address: String, website: String, account: String,
            focus: String?, subjects: List<String?>,
        ): HouseholdAddition {
            val entity = NewEntity.provider(name, job, phone, email, address, website, account)
            val extra = AddedWith.provider(job, focus, subjects)
            return HouseholdAddition(HomeRequests.addEntity(entity, extra), HelperKinds.addedNote(name, job), HouseholdArea.job(job))
        }
    }
}

/** Answers may survive a trip back to the type picker. Submit only the
 * details for the selected appliance and its opted-in reminders. */
internal data class ApplianceAddition(
    val answers: ApplianceAnswers,
    val brand: String,
    val model: String,
    val serial: String,
    val location: String,
    val installedBetween: String?,
    val energy: Map<EnergyField, String>,
    val venting: String?,
    val heater: String?,
    val fuel: String?,
    val otherFuel: String,
) {
    fun details(): Map<String, Any> = buildMap {
        installedBetween?.let { put("installed_between", it) }
        putAll(answers.filterDetails())
        putAll(EnergyField.detailsFor(answers.kind, energy) ?: unreadable("energy"))
        when (answers.kind) {
            "smoke_alarm" -> {
                answers.alarmCount.trim().toLongOrNull()?.let { put("alarm_count", it) }
                answers.batteryType?.trim()?.takeIf { it.isNotBlank() }?.let { put("battery_type", it) }
            }
            "dryer" -> venting?.let { put("dryer_venting", it) }
            "water_heater" -> {
                heater?.let { put("water_heater_type", it) }
                fuel?.takeIf { it.isNotBlank() }?.let { put("fuel", it) }
                otherFuel.trim().takeIf { it.isNotEmpty() }?.let { put("free:Other fuel", it) }
            }
        }
    }

    val kind get() = ApplianceKinds.all.firstOrNull { it.id == answers.kind }?.id ?: "other"
    val entity get() = NewEntity.appliance(answers.name.trim(), kind, brand, model, serial, location)
}

/** Immutable key for the sheet's read. An old result is never joined to new answers. */
internal data class ApplianceInput(
    val form: ApplianceAddition,
    val today: LocalDate,
    val id: String,
    val owner: String?,
) {
    val choices get() = form.answers.choices(today)
    fun request() = HomeRequests.planAppliance(form.entity, AddedWith.appliance(this), choices)
}

internal class ReviewedAppliance(val input: ApplianceInput, val plan: AppliancePlan) {
    val reminders = plan.tasks.map(input.form.answers::reminder)

    fun confirm(current: ApplianceInput): HouseholdAddition? {
        if (input != current) return null
        val form = input.form
        val kind = form.kind
        val kitchen = HouseholdArea.Kitchen.takeIf { kind == "other" && HouseholdArea.inKitchen(form.location) }
        return HouseholdAddition(
            HomeRequests.addEntity(form.entity, AddedWith.appliance(input, this)),
            HomeWords.addedNote(form.answers.name.trim(), HomeEntityType.Appliance, kind),
            HouseholdArea.equipment(kind), kitchen, reminders.isNotEmpty(),
        )
    }
}

package org.homefellow.app.family

import java.time.LocalDate
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreSave
import org.homefellow.app.core.SavedRow
import org.homefellow.app.core.unreadable

/** Keep a revision with the exact form to be sent. A retry sends this same CoreSave. */
internal object ChoreForms {
    private fun form(op: CoreOperation, fields: Map<String, Any?>) =
        CoreSave(op, fields, SavedRow.Companion::decode)

    fun chore(editing: ChoreDefinition?, title: String, icon: String, days: Int, stars: Int, children: List<String>): CoreSave<SavedRow> {
        val fields = mapOf(
            "title" to title.trim(), "icon" to icon, "days" to days, "stars" to stars,
            "for_whom" to children.toList(),
        )
        val target = editing?.target() ?: return form(CoreOperation.AddChore, mapOf("chore" to fields))
        return form(CoreOperation.ChangeChore, mapOf(
            "chore" to target.id, "revision" to target.revision, "change" to fields,
        ))
    }

    fun remove(target: ChoreTarget) = form(CoreOperation.RemoveChore, mapOf(
        "chore" to target.id, "revision" to target.revision,
    ))

    fun addGoal(child: String?, previous: ChoreGoal?, title: String, icon: String, stars: Int): CoreSave<SavedRow> {
        if (previous != null && previous.child != child) unreadable("child")
        val reward = buildMap {
            put("title", title.trim())
            put("icon", icon)
            put("stars", stars)
            child?.let { put("child", it) }
        }
        return form(CoreOperation.AddReward, mapOf("reward" to reward, "previous" to previous?.revision()))
    }

    fun editGoal(goal: ChoreGoal, title: String, icon: String, stars: Int) = form(CoreOperation.ChangeReward, mapOf(
        "reward" to goal.reward, "revision" to goal.revision(), "title" to title.trim(), "icon" to icon, "stars" to stars,
    ))

    fun removeGoal(goal: ChoreGoal) = form(CoreOperation.RemoveReward, mapOf(
        "reward" to goal.reward, "revision" to goal.revision(),
    ))

    fun tick(target: ChoreTarget, child: String, on: LocalDate, shared: Boolean) =
        FamilyRequests.tickChore(target.id, child, on, target.revision, child.takeIf { shared })

    fun takeBack(tick: String, entry: String?, code: String? = null) =
        FamilyRequests.takeBackStar(tick, entry ?: unreadable("entry"), code, null)

    fun give(goal: ChoreGoal, on: LocalDate, code: String? = null) =
        FamilyRequests.giveReward(goal.reward, on, goal.revision(), code, null)
}

/** Personal actions use the normal refresh, sync and Undo coordinator. */
internal object ChoresActions {
    const val MAX_REWARD_STARS = 999

    suspend fun loadChores(model: HomeModel, on: LocalDate) = model.read(ChoreChart.on(on))

    suspend fun tickChore(model: HomeModel, target: ChoreTarget, child: String, on: LocalDate) =
        model.save(ChoreForms.tick(target, child, on, shared = false))

    suspend fun takeBackStar(model: HomeModel, tick: ChoreTick) =
        model.save(ChoreForms.takeBack(tick.id, tick.entry))

    suspend fun giveReward(model: HomeModel, goal: ChoreGoal, on: LocalDate) =
        model.save(ChoreForms.give(goal, on))

    suspend fun removeChore(model: HomeModel, target: ChoreTarget) = model.save(ChoreForms.remove(target))

    suspend fun removeReward(model: HomeModel, goal: ChoreGoal) = model.save(ChoreForms.removeGoal(goal))
}

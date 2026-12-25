package org.homefellow.app.family

import java.time.LocalDate
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.screen.screenChores
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ChoreChartTest {
    private val day = LocalDate.parse("2026-12-02")
    private val task = "a".repeat(64)
    private val goal = "b".repeat(64)
    private fun reply() = JSONObject("""{"chores":{
      "on":"$day","family":null,"children":[
      {"child":"nora","name":"Nora","stars":2,"left":0,
       "goal":{"reward":"film","title":"Movie night","child":"nora","stars":2,"have":2,"reached":true,"edit_revision":"$goal"},
       "chores":[{"chore":"feed","title":"Feed Biscuit","icon":"bowl","days":127,"stars":3,"edit_revision":"$task",
                  "done":{"id":"tick","entry":"entry","at":"2026-12-02T10:00:00Z","screen":"Kitchen","stars":2}}]}],
      "chores":[{"id":"feed","title":"Feed Biscuit","icon":"bowl","days":127,"stars":3,"for_whom":["nora"],"edit_revision":"$task"}]
    }}""")

    @Test fun oneReadingKeepsTheAssignmentAndTheOriginalCreditOnEverySurface() {
        val board = ChoreChart.on(day).decode(reply())
        val kid = board.children.single()
        val row = kid.chores.single()
        val wall = kid.screenChores().single()
        assertEquals(2, wall.stars)
        assertEquals("entry", wall.entry)
        assertEquals("Kitchen", row.done?.screen)
        assertEquals(board.chores.single().target(), wall.target())
        assertEquals(row.target(), wall.target())
        val tap = ChoreForms.tick(row.target(), kid.child, day, shared = true)
        assertEquals(task, tap.fields["revision"])
        assertEquals(kid.child, tap.fields["by"])
        assertFalse(ChoreForms.tick(row.target(), kid.child, day, shared = false).fields.containsKey("by"))
        val take = ChoreForms.takeBack(requireNotNull(wall.tick), wall.entry)
        assertEquals(mapOf("tick" to "tick", "entry" to "entry"), take.fields)
        val savedGoal = requireNotNull(kid.goal)
        val gift = ChoreForms.give(savedGoal, day)
        assertEquals(goal, gift.fields["revision"])
        assertFalse(gift.fields.containsKey("code"))
        assertNotEquals(gift.token, ChoreForms.give(savedGoal, day).token)
        val add = ChoreForms.addGoal(null, null, "Picnic", "park", 8)
        assertTrue(add.fields.containsKey("previous"))
        assertNull(add.fields["previous"])
        assertEquals(goal, ChoreForms.addGoal(kid.child, savedGoal, "Picnic", "park", 8).fields["previous"])
        assertThrows(CoreRefusal::class.java) { ChoreForms.addGoal(null, savedGoal, "Picnic", "park", 8) }
    }

    @Test fun damagedChartsNeverInferAStarOrBindARewardToAnotherRecipient() {
        fun rejects(edit: (JSONObject, JSONObject) -> Unit) {
            val raw = reply()
            val chart = raw.getJSONObject("chores")
            edit(chart, chart.getJSONArray("children").getJSONObject(0))
            assertThrows(CoreRefusal::class.java) { ChoreChart.on(day).decode(raw) }
        }
        rejects { chart, _ -> chart.put("on", "2026-12-03") }
        rejects { chart, _ -> chart.getJSONArray("chores").getJSONObject(0).remove("edit_revision") }
        rejects { chart, _ -> chart.getJSONArray("chores").getJSONObject(0).put("edit_revision", goal) }
        rejects { chart, child -> chart.getJSONArray("children").put(child) }
        rejects { _, child -> child.getJSONObject("goal").put("child", "eli") }
        rejects { _, child -> child.getJSONObject("goal").put("have", "2") }
        rejects { _, child -> child.getJSONArray("chores").getJSONObject(0).put("stars", 0) }
        rejects { _, child -> child.getJSONArray("chores").getJSONObject(0).getJSONObject("done").remove("entry") }
        rejects { _, child -> child.put("chores", 1) }
    }
}

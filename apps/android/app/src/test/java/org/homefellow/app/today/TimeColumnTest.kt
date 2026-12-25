package org.homefellow.app.today

import org.junit.Assert.assertEquals
import org.junit.Test

/** An event's time keeps one size; a long one breaks after its "to" (android-tablet-r3n004). */
class TimeColumnTest {
    @Test
    fun aTimeBreaksOnlyAfterTo() {
        assertEquals("4:30 to 5:15 pm", TimeColumn.breakable("4:30 to 5:15 pm"))
        assertEquals("10:30 am to 12:15 pm", TimeColumn.breakable("10:30 am to 12:15 pm"))
        assertEquals("All day", TimeColumn.breakable("All day"))
        assertEquals("9 am", TimeColumn.breakable("9 am"))
    }
}

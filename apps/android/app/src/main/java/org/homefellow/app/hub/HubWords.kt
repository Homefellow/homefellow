package org.homefellow.app.hub

/**
 * Every word the household's home hub is shown with (docs/app.md, "The words"): warm, plain, sentence case, no
 * exclamation marks, and never the machinery's own names. The same words as the iPhone, iPad and Mac apps.
 */
object HubWords {
    /** A hub's row in Devices and the line on its page. */
    const val ALWAYS_ON = "Always-on Homefellow"

    const val WHAT_IT_CAN_DO = "What it can do"
    const val LISTS = "Lists"
    const val LISTS_DETAIL = "Can add to lists and tick them off"
    const val CALENDARS = "Calendars"
    const val CALENDARS_DETAIL = "Can keep subscribed calendars up to date"
    const val TODOS = "To-dos"
    const val TODOS_DETAIL = "Can add and tick to-dos"
    const val HOME = "Home details"
    const val HOME_DETAIL = "Can add details and notes"
    const val NEVER_REMOVES = "It never removes anything."

    /** The address field: `http://` or `https://` at home, or the hub's `iroh://` address for away from home. */
    const val LOCAL_ADDRESS = "Home hub address"
    const val ADDRESS_EXAMPLE = "http://home.local:7420 or iroh://…"
    const val ADDRESS_FOOTER =
        "Where this phone finds the home hub: its address at home, or its iroh:// address for when you're away. Kept on this phone only."
    const val PHONE = "phone"
    const val TABLET = "tablet"
    const val SAVE = "Save"
    const val SAVED = "Saved"

    /** [ADDRESS_FOOTER] for this kind of device: "Where this tablet finds … Kept on this tablet only." */
    fun addressFooter(device: String): String =
        "Where this $device finds the home hub: its address at home, or its iroh:// address for when you're away. Kept on this $device only."

    /** Every word above, for the tests that read them. */
    val ALL: List<String> = listOf(
        ALWAYS_ON, WHAT_IT_CAN_DO, LISTS, LISTS_DETAIL, CALENDARS, CALENDARS_DETAIL, TODOS, TODOS_DETAIL, HOME,
        HOME_DETAIL, NEVER_REMOVES, LOCAL_ADDRESS, ADDRESS_EXAMPLE, ADDRESS_FOOTER, addressFooter(TABLET), SAVE, SAVED,
    )
}

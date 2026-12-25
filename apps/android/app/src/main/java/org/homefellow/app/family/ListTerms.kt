// Generated from assets/design/lists.en.json by scripts/contracts/terms.py --write.
package org.homefellow.app.family

internal object ListTerms {
    fun listCount(count: Int): String {
        if (count == 1) return "${count} list"
        return "${count} lists"
    }
    fun toGet(count: Int): String {
        if (count == 0) return "Nothing to get"
        return "${count} to get"
    }
    fun tickedOff(count: Int): String {
        return "${count} ticked off"
    }
    fun itemsToGet(count: Int): String {
        if (count == 1) return "${count} item to get"
        return "${count} items to get"
    }
}

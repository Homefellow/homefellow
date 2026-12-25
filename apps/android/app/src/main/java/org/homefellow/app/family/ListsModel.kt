package org.homefellow.app.family

import org.homefellow.app.home.HomeReads
import org.homefellow.app.home.HomeListsData
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CardGiftcard
import androidx.compose.material.icons.outlined.Checklist
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Inventory2
import androidx.compose.material.icons.outlined.LocalMall
import androidx.compose.material.icons.outlined.ShoppingBag
import androidx.compose.material.icons.outlined.ShoppingCart
import androidx.compose.ui.graphics.vector.ImageVector
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale
import org.homefellow.app.HomeModel
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.friendlyMessage

/** Who added a list item and when. */
data class ListAdder(
    val person: String?,
    val screen: String?,
    val at: Instant?,
)

/** One item on a shared list. */
data class ListItem(
    val id: String,
    val text: String,
    val ticked: Boolean,
    val added: ListAdder?,
)

/** Summary row in the Lists overview. */
data class ListSummary(
    val id: String,
    val name: String,
    val icon: String?,
    val groceries: Boolean,
    val made: Boolean,
    val isPrivate: Boolean,
    val toGet: Int,
    val addedBy: List<String>,
)

/** Full list view returned by the core's `list` command. */
data class FamilyListView(
    val id: String,
    val name: String,
    val icon: String?,
    val groceries: Boolean,
    val made: Boolean,
    val isPrivate: Boolean,
    val toGet: List<ListItem>,
    val ticked: List<ListItem>,
    val chips: List<String>,
    val suggestions: List<String> = emptyList(),
)

/** Shared icon vocabulary for lists, matching iOS (`ListsWords.icons`) and family screen (`Symbols.list`). */
object ListIcons {
    val keys: List<String> = listOf("cart", "basket", "box", "bag", "gift", "home", "list")

    val options: List<Pair<String, ImageVector>> = keys.map { key -> key to vector(key, groceries = false) }

    fun vector(key: String?, groceries: Boolean = false): ImageVector = when (key) {
        "cart" -> Icons.Outlined.ShoppingCart
        "basket" -> Icons.Outlined.LocalMall
        "box" -> Icons.Outlined.Inventory2
        "bag" -> Icons.Outlined.ShoppingBag
        "gift" -> Icons.Outlined.CardGiftcard
        "home" -> Icons.Outlined.Home
        "list" -> Icons.Outlined.Checklist
        else -> if (groceries) Icons.Outlined.ShoppingCart else Icons.Outlined.Checklist
    }

    fun label(key: String?): String = when (key) {
        "cart" -> "Cart"
        "basket" -> "Basket"
        "box" -> "Box"
        "bag" -> "Bag"
        "gift" -> "Gift"
        "home" -> "House"
        else -> "List"
    }
}

/** Plain words and input parsing for Shared Lists (matching iOS `ListsWords`). */
object ListsWords {

    fun summary(lists: List<ListSummary>): String {
        val count = ListTerms.listCount(lists.size)
        return "$count · ${toGet(lists.sumOf { it.toGet })}"
    }

    fun toGet(count: Int): String = ListTerms.toGet(count.coerceAtLeast(0))

    fun tickedOff(count: Int): String = ListTerms.tickedOff(count)

    /** How many of a list's things to get a phone's Lists names under its count. */
    const val PREVIEW_MOST = 4

    /**
     * A phone's list row names the first of what's to get, newest first, as one line (iOS `ListsPreview.line`):
     * "Dog food, Bananas, Whipped cream, Milk".
     */
    fun previewLine(items: List<String>): String = items.take(PREVIEW_MOST).joinToString(", ")

    /**
     * The preview as one line that ends at a whole thing (android-phone-r3n001): as many of the first things as fit
     * [maxWidth] whole, never a name broken across lines or cut ("Phone / chargers"); the count above says how many
     * there are. At least the first (cut with "…" only if it alone is too long).
     */
    fun previewFitting(items: List<String>, maxWidth: Int, width: (String) -> Int): String {
        val first = items.take(PREVIEW_MOST)
        for (k in first.size downTo 1) {
            val line = first.take(k).joinToString(", ")
            if (width(line) <= maxWidth) return line
        }
        return first.firstOrNull().orEmpty()
    }

    /** A wide list's Ticked off while nothing is (atab-055). */
    const val NOTHING_TICKED = "Nothing ticked off yet."

    /** What Share sends (iOS `ListWide.shareText`): the list's name, then each thing to get on its own line. */
    fun shareText(list: FamilyListView): String =
        (listOf(list.name) + list.toGet.map { "\u2022 ${it.text}" }).joinToString("\n")

    /**
     * "Ticked off milk", "Added peanut butter": lowers only the first letter unless the text
     * contains another uppercase letter (like an acronym) or starts with a possessive name ("Ivy's floaties").
     */
    fun note(verb: String, text: String): String {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return verb
        val firstWord = trimmed.substringBefore(' ')
        val isPossessiveName = firstWord.first().isUpperCase() &&
            (firstWord.endsWith("'s") || firstWord.endsWith("’s"))
        val hasLaterUpper = trimmed.first().isUpperCase() && trimmed.drop(1).any { it.isUpperCase() }
        val keep = isPossessiveName || hasLaterUpper
        val formatted = if (keep) trimmed else trimmed.replaceFirstChar { it.lowercase(Locale.getDefault()) }
        return "$verb $formatted"
    }

    /** Who added an item and when: "Added by Jo, yesterday", "Added on the kitchen screen, Tuesday". */
    fun addedBy(
        adder: ListAdder?,
        personName: String?,
        today: LocalDate,
        zone: ZoneId,
    ): String? {
        if (adder == null) return null
        val whenLabel = adder.at?.let { instant ->
            val day = instant.atZone(zone).toLocalDate()
            val diff = ChronoUnit.DAYS.between(day, today)
            when (diff) {
                0L -> "today"
                1L -> "yesterday"
                in 2L..6L -> day.format(DateTimeFormatter.ofPattern("EEEE", Locale.getDefault()))
                else -> day.format(DateTimeFormatter.ofPattern("MMMM d", Locale.getDefault()))
            }
        }
        val midScreen = adder.screen?.let(::midSentence)
        return when {
            midScreen != null && whenLabel != null -> "Added on $midScreen, $whenLabel"
            midScreen != null -> "Added on $midScreen"
            !personName.isNullOrBlank() && whenLabel != null -> "Added by $personName, $whenLabel"
            !personName.isNullOrBlank() -> "Added by $personName"
            whenLabel != null -> "Added $whenLabel"
            else -> null
        }
    }

    /**
     * What's typed, as one thing, exactly as typed (the core never reads it for meaning, and the iPhone doesn't split
     * at commas): "milk, eggs" is one thing. Only the ends are trimmed and a pasted line break becomes a space.
     */
    fun typedItem(raw: String): String? =
        raw.replace("\r\n", " ").replace('\n', ' ').replace('\r', ' ').trim().takeIf { it.isNotEmpty() }

    /** What the list says when listening stops: nothing after a quiet spell (it simply ends), else the iPhone's sentence. */
    fun micProblem(problem: String): String? =
        if (problem.startsWith("Stopped listening after a quiet spell")) null else MIC_FAILED

    /** The delete question's button: "Delete Costco". */
    fun deleteButton(listName: String): String = "Delete $listName"

    const val NOTHING_TO_GET = "Nothing to get."
    const val DELETED = "This list was deleted."
    const val EDIT_ITEM_TITLE = "Edit"
    const val LISTENING = "Listening. Each pause adds one thing."
    const val PREPARING = "Getting speech ready…"
    const val MIC_FAILED = "Couldn't listen right now. Check microphone access in Settings, or type instead."
    const val MIC_COULD_NOT_START = "Couldn't start listening. Check microphone access in Settings, or type instead."

    /**
     * The names the mic listens out for: everyone at home, as the iPhone's `HomeStore.everyone` (people, pets, vehicles,
     * appliances and helpers), from a `home_lists` reply; each once, gone ones left out.
     */
    fun everyoneNames(home: HomeListsData): List<String> = home.activeNames.distinct()

    /** "Added peanut butter. Say the next thing." */
    fun heard(phrase: String): String = "Added ${phrase.lowercase(Locale.getDefault())}. Say the next thing."

    /** How long a ticked thing stays struck before it folds away: Motion's done hold, or a moment with Reduce Motion. */
    fun tickHoldMillis(reduceMotion: Boolean): Long = if (reduceMotion) 200L else org.homefellow.app.design.Motion.DONE_HOLD.toLong()

    private fun midSentence(name: String): String {
        val t = name.trim()
        return if (t.startsWith("The ", ignoreCase = false)) {
            "the " + t.drop(4)
        } else if (t.startsWith("the ", ignoreCase = false)) {
            t
        } else {
            "the $t"
        }
    }
}

/** Core command wrappers for Shared Lists, always routing saves through [HomeModel.save]. */
internal object ListsActions {
    private val DELETED_CODES = setOf("not_there", "row_not_there", "unknown_list")

    fun isDeletedListRefusal(e: CoreRefusal): Boolean = e.code in DELETED_CODES

    suspend fun loadEveryoneNames(model: HomeModel): List<String> = runCatching {
        ListsWords.everyoneNames(model.read(HomeReads.lists()))
    }.getOrDefault(emptyList())

    suspend fun loadLists(model: HomeModel) = model.read(ListReads.summaries)

    suspend fun loadList(model: HomeModel, listId: String) = model.read(ListReads.list(listId))

    suspend fun setPrivate(model: HomeModel, listId: String, isPrivate: Boolean) =
        model.save(ListChanges.visibility(listId, isPrivate))

    suspend fun removeList(model: HomeModel, listId: String) = model.save(ListChanges.removeList(listId))

    suspend fun addItems(model: HomeModel, listId: String, texts: List<String>) =
        model.save(ListChanges.add(listId, texts))

    suspend fun tickItem(model: HomeModel, itemId: String, ticked: Boolean) =
        model.save(ListChanges.tick(itemId, ticked))

    suspend fun editItem(model: HomeModel, itemId: String, text: String) = model.save(ListChanges.edit(itemId, text))

    suspend fun removeItem(model: HomeModel, itemId: String) = model.save(ListChanges.removeItem(itemId))

    suspend fun clearTicked(model: HomeModel, listId: String) = model.save(ListChanges.clearTicked(listId))

    /** Undoes a previous saving command entry (grown-up devices only). */
    suspend fun undo(model: HomeModel, entry: String?) {
        if (entry.isNullOrBlank()) return
        try {
            model.undo(entry)
        } catch (e: CoreRefusal) {
            model.showToast(e.friendlyMessage())
        }
    }

    /** Shows an undoable toast on grown-up devices, or a plain toast without Undo on child devices. */
    fun showUndoOrToast(
        model: HomeModel,
        isChild: Boolean,
        message: String,
        entry: String?,
        onAfterUndo: (suspend () -> Unit)? = null,
    ) {
        if (isChild || entry.isNullOrBlank()) {
            model.showToast(message)
        } else {
            model.showUndo(message) {
                undo(model, entry)
                onAfterUndo?.invoke()
            }
        }
    }
}

/** Personal fields live for the membership, across rotations and trips to other places. */
internal class PersonalDrafts {
    private val lists = mutableMapOf<String, ListEntryDraft>()
    private val questions = mutableMapOf<Pair<String?, Boolean>, androidx.compose.runtime.MutableState<String>>()
    fun forgetLists() = lists.clear()
    fun list(id: String) = lists.getOrPut(id) { ListEntryDraft(id) }
    fun holds(id: String, draft: ListEntryDraft) = lists[id] === draft
    fun question(chat: String?, hub: Boolean) = questions.getOrPut(chat to hub) { mutableStateOf("") }
    fun forget(chat: String) { questions.remove(chat to false) }
}

/** One tap belongs to one list, including when the editor closes before a reply.
 * A later tap on the same words is a new add. Only Retry reuses this delivery. */
internal class PendingListItem(val list: String, val text: String) {
    val request = ListChanges.add(list, listOf(text))
}

internal class ListEntryDraft(private val list: String) {
    private var restored: PendingListItem? = null
    private var fieldText by mutableStateOf("")
    var text: String
        get() = fieldText
        set(value) {
            if (value != fieldText) restored = null
            fieldText = value
        }

    val unsent = mutableStateListOf<PendingListItem>()

    fun take(retry: PendingListItem? = null): PendingListItem? {
        if (retry != null) return retry.takeIf { it.list == list && unsent.remove(it) }
        val words = ListsWords.typedItem(text) ?: return null
        val pending = restored ?: PendingListItem(list, words)
        text = ""
        return pending
    }

    fun recover(item: PendingListItem) {
        if (item.list != list) return
        if (text.isEmpty()) {
            text = item.text
            restored = item
        } else unsent.add(item)
    }
}

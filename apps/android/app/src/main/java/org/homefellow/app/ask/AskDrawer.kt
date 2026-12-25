package org.homefellow.app.ask

import org.homefellow.app.ThisDevice
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.outlined.Chat
import androidx.compose.material.icons.filled.AddComment
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.CalendarToday
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.Normalizer
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale
import org.homefellow.app.PersonSummary
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar
import org.homefellow.app.design.Space
import org.homefellow.app.today.TodayWords

/** One dated group in the Ask chat drawer (`Today`, `Yesterday`, `Earlier this week`, `Earlier`). */
data class AskChatGroup(
    val name: String,
    val chats: List<AskChatSummary>,
)

/** Pure grouping, search, and timestamp formatting for the Ask chat drawer (port of iOS `AskDrawerList`). */
object AskDrawerList {
    private val WEEKDAY_FMT = DateTimeFormatter.ofPattern("EEEE", Locale.US)
    private val MONTH_DAY_FMT = DateTimeFormatter.ofPattern("MMMM d", Locale.US)
    private val DIACRITICS = Regex("\\p{InCombiningDiacriticalMarks}+")

    /** Groups chats into `Today`, `Yesterday`, `Earlier this week`, and `Earlier`, omitting empty groups. */
    fun groups(chats: List<AskChatSummary>, today: LocalDate, zone: ZoneId): List<AskChatGroup> {
        val todayList = mutableListOf<AskChatSummary>()
        val yesterdayList = mutableListOf<AskChatSummary>()
        val weekList = mutableListOf<AskChatSummary>()
        val earlierList = mutableListOf<AskChatSummary>()

        for (c in chats) {
            val instant = parseInstant(c.lastAt)
            if (instant == null) {
                earlierList += c
                continue
            }
            val day = instant.atZone(zone).toLocalDate()
            val back = ChronoUnit.DAYS.between(day, today)
            when {
                back <= 0L -> todayList += c
                back == 1L -> yesterdayList += c
                back < 7L -> weekList += c
                else -> earlierList += c
            }
        }
        return listOf(
            AskChatGroup("Today", todayList),
            AskChatGroup("Yesterday", yesterdayList),
            AskChatGroup("Earlier this week", weekList),
            AskChatGroup("Earlier", earlierList),
        ).filter { it.chats.isNotEmpty() }
    }

    /** Case- and accent-insensitive search across chat titles and questions. */
    fun matching(chats: List<AskChatSummary>, query: String): List<AskChatSummary> {
        val needle = foldForSearch(query)
        if (needle.isEmpty()) return chats
        return chats.filter { chat ->
            foldForSearch(chat.title).contains(needle) ||
                chat.questions.any { foldForSearch(it).contains(needle) }
        }
    }

    /** When a chat was last asked: the time today and yesterday ("9:41 am"), the weekday this week, else the day ("November 28"). */
    fun whenLabel(lastAt: String, today: LocalDate, zone: ZoneId): String {
        val instant = parseInstant(lastAt) ?: return ""
        val zoned = instant.atZone(zone)
        val day = zoned.toLocalDate()
        val back = ChronoUnit.DAYS.between(day, today)
        return when {
            back <= 1L -> TodayWords.clock(zoned.hour, zoned.minute)
            back < 7L -> WEEKDAY_FMT.format(day)
            else -> MONTH_DAY_FMT.format(day)
        }
    }

    fun parseInstant(raw: String?): Instant? {
        val trimmed = raw?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        return runCatching { Instant.parse(trimmed) }.getOrNull()
    }

    private fun foldForSearch(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ""
        val decomposed = Normalizer.normalize(trimmed, Normalizer.Form.NFD)
        return DIACRITICS.replace(decomposed, "").lowercase(Locale.ROOT)
    }
}

/**
 * Grouped, searchable Ask chat drawer sheet (parity with iOS `AskDrawer.swift`).
 * Shows New chat, search field, chats grouped by Today / Yesterday / Earlier this week / Earlier
 * with entity faces, and a footer linking to Ask Model Settings.
 */
@Composable
internal fun AskDrawerSheet(
    chats: List<AskChatSummary>,
    activeChatId: String?,
    today: LocalDate,
    zone: ZoneId,
    peopleById: Map<String, PersonSummary>,
    placeLabel: String,
    onNewChat: () -> Unit,
    onSelect: (AskChatSummary) -> Unit,
    onDelete: (AskChatSummary) -> Unit,
    onOpenAskUses: () -> Unit,
    onDismiss: () -> Unit,
    /** A tablet's chats column, always there beside the chat: its pane's width, no lift, Back not its own. */
    permanent: Boolean = false,
) {
    var search by remember { mutableStateOf("") }
    val filtered = remember(chats, search) { AskDrawerList.matching(chats, search) }
    val groups = remember(filtered, today, zone) { AskDrawerList.groups(filtered, today, zone) }

    androidx.activity.compose.BackHandler(enabled = !permanent, onBack = onDismiss)
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    var searching by remember { mutableStateOf(false) }
    val closeAfter = with(LocalDensity.current) { 50.dp.toPx() }

    // The drawer, at the leading edge over the chat: 86% of the width, no wider than 420 dp. A swipe back closes it.
    Surface(
        color = Palette.Sheet,
        shadowElevation = if (permanent) 0.dp else 16.dp,
        modifier = Modifier
            .then(if (permanent) Modifier.fillMaxWidth() else Modifier.widthIn(max = 420.dp).fillMaxWidth(0.86f))
            .fillMaxHeight()
            .pointerInput(Unit) {
                var dragged = 0f
                detectHorizontalDragGestures(
                    onDragStart = { dragged = 0f },
                    onDragEnd = { if (dragged < -closeAfter) onDismiss() },
                ) { _, amount -> dragged += amount }
            },
    ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .padding(horizontal = Space.m)
                        .padding(top = Space.s),
                ) {
                    // New chat row
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .clickable(onClick = onNewChat)
                            .padding(horizontal = 4.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(CircleShape)
                                .background(Palette.Ink.copy(alpha = 0.08f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Filled.AddComment,
                                contentDescription = null,
                                tint = Palette.Ink,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        Text("New chat", style = Look.item)
                    }

                    // The search: a clear button while there's text, Cancel while typing (clears it and lowers the
                    // keyboard); closing the drawer clears it too. With no chats there's nothing to search, so no
                    // field over nothing (android-tablet-r2n005), as the iPad.
                    if (chats.isNotEmpty()) {
                    Spacer(Modifier.height(6.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OutlinedTextField(
                            value = search,
                            onValueChange = { search = it },
                            placeholder = { Text("Search chats", style = Look.body.copy(color = Palette.Ink3)) },
                            leadingIcon = {
                                Icon(Icons.Outlined.Search, contentDescription = null, tint = Palette.Ink2)
                            },
                            trailingIcon = if (search.isNotEmpty()) {
                                {
                                    IconButton(onClick = { search = "" }) {
                                        Icon(Icons.Filled.Close, contentDescription = "Clear search", tint = Palette.Ink2)
                                    }
                                }
                            } else null,
                            singleLine = true,
                            shape = RoundedCornerShape(14.dp),
                            colors = OutlinedTextFieldDefaults.colors(
                                focusedContainerColor = Palette.Cream,
                                unfocusedContainerColor = Palette.Cream,
                                focusedBorderColor = Palette.Accent,
                                unfocusedBorderColor = Palette.Line,
                            ),
                            modifier = Modifier
                                .weight(1f)
                                .onFocusChanged { searching = it.isFocused },
                        )
                        if (searching) {
                            TextButton(onClick = {
                                search = ""
                                focusManager.clearFocus()
                                keyboard?.hide()
                            }) {
                                Text("Cancel", style = Look.body.copy(color = Palette.Ink))
                            }
                        }
                    }
                    }

                    Spacer(Modifier.height(10.dp))

                    // Grouped list
                    Box(Modifier.weight(1f).fillMaxWidth()) {
                        when {
                            chats.isEmpty() && permanent -> {
                                // The chats column with none yet (android-tablet-r2n005): a quiet, centred empty state,
                                // not one line over a column of nothing.
                                Column(
                                    modifier = Modifier.fillMaxSize().padding(bottom = 64.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.Center,
                                ) {
                                    Box(
                                        Modifier.size(56.dp).clip(androidx.compose.foundation.shape.CircleShape).background(Palette.IconDisc),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            imageVector = androidx.compose.material.icons.Icons.AutoMirrored.Outlined.Chat,
                                            contentDescription = null,
                                            tint = Palette.Ink2,
                                            modifier = Modifier.size(26.dp),
                                        )
                                    }
                                    Spacer(Modifier.height(Space.s))
                                    Text(text = "No chats yet.", style = Look.body.copy(color = Palette.Ink2))
                                }
                            }
                            chats.isEmpty() -> {
                                Text(
                                    text = "No chats yet.",
                                    style = Look.body.copy(color = Palette.Ink2),
                                    modifier = Modifier.padding(vertical = 18.dp),
                                )
                            }
                            groups.isEmpty() && search.isNotBlank() -> {
                                Text(
                                    text = "No chats about \u201C${search.trim()}\u201D.",
                                    style = Look.body.copy(color = Palette.Ink2),
                                    modifier = Modifier.padding(vertical = 18.dp),
                                )
                            }
                            else -> {
                                LazyColumn(
                                    modifier = Modifier.fillMaxSize(),
                                    contentPadding = PaddingValues(bottom = 12.dp),
                                    verticalArrangement = Arrangement.spacedBy(4.dp),
                                ) {
                                    groups.forEach { group ->
                                        item(key = "header-${group.name}") {
                                            Text(
                                                text = group.name,
                                                style = Look.item.copy(color = Palette.Ink),
                                                modifier = Modifier.padding(top = 10.dp, bottom = 4.dp),
                                            )
                                        }
                                        items(group.chats, key = { it.id }) { chat ->
                                            AskDrawerRow(
                                                chat = chat,
                                                selected = chat.id == activeChatId,
                                                today = today,
                                                zone = zone,
                                                peopleById = peopleById,
                                                onSelect = { onSelect(chat) },
                                                onDelete = { onDelete(chat) },
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Footer: Chats stay on this device + Ask runs on...
                    HorizontalDivider(color = Palette.Line)
                    Spacer(Modifier.height(10.dp))
                    // Said once on the screen (android-tablet-r2n005): beside an empty chat, which says it above the
                    // question box, the column doesn't say it too.
                    if (!permanent || chats.isNotEmpty()) {
                        Text(
                            text = "Chats stay on this ${ThisDevice.word}.",
                            style = Look.small.copy(color = Palette.Ink2),
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .clickable(onClick = onOpenAskUses)
                            .padding(vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Ask runs $placeLabel",
                            style = Look.body.copy(color = Palette.Ink, fontWeight = FontWeight.Medium),
                            modifier = Modifier.weight(1f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(
                            imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                            contentDescription = null,
                            tint = Palette.Ink3,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
    }
}

/** One chat: its title, the faces of who and what it was about, and when it was last asked. Swipe or long-press to delete. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun AskDrawerRow(
    chat: AskChatSummary,
    selected: Boolean,
    today: LocalDate,
    zone: ZoneId,
    peopleById: Map<String, PersonSummary>,
    onSelect: () -> Unit,
    onDelete: () -> Unit,
) {
    var menu by remember(chat.id) { mutableStateOf(false) }
    val dismissState = rememberSwipeToDismissBoxState(
        confirmValueChange = { value ->
            if (value == SwipeToDismissBoxValue.EndToStart) onDelete()
            false
        },
        positionalThreshold = { it * 0.5f },
    )
    SwipeToDismissBox(
        state = dismissState,
        enableDismissFromStartToEnd = false,
        backgroundContent = {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (dismissState.dismissDirection == SwipeToDismissBoxValue.EndToStart) Palette.Error else Color.Transparent)
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.CenterEnd,
            ) {
                if (dismissState.dismissDirection == SwipeToDismissBoxValue.EndToStart) {
                    Text("Delete", style = Look.body.copy(color = Palette.White, fontWeight = FontWeight.SemiBold))
                }
            }
        },
    ) {
    Box {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(if (selected) Palette.Selection else Palette.Sheet)
            .combinedClickable(onClick = onSelect, onLongClick = { menu = true }, onLongClickLabel = "Delete")
            .padding(horizontal = 10.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                text = chat.title,
                style = Look.item,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (chat.about.isNotEmpty() || chat.days) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy((-4).dp),
                    ) {
                        chat.about.take(4).forEach { about ->
                            val person = peopleById[about.entity]
                            Box(
                                modifier = Modifier
                                    .size(22.dp)
                                    .clip(CircleShape)
                                    .border(1.5.dp, Palette.Sheet, CircleShape),
                            ) {
                                PersonAvatar(
                                    id = about.entity,
                                    name = person?.name ?: about.name,
                                    picture = person?.picture,
                                    colour = person?.colour,
                                    size = 22.dp,
                                )
                            }
                        }
                        if (chat.days) {
                            Box(
                                modifier = Modifier
                                    .size(22.dp)
                                    .clip(CircleShape)
                                    .background(Palette.Cream)
                                    .border(1.5.dp, Palette.Sheet, CircleShape),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Outlined.CalendarToday,
                                    contentDescription = null,
                                    tint = Palette.Ink2,
                                    modifier = Modifier.size(11.dp),
                                )
                            }
                        }
                    }
                }
                val whenText = AskDrawerList.whenLabel(chat.lastAt, today, zone)
                if (whenText.isNotEmpty()) {
                    Text(
                        text = whenText,
                        style = Look.small.copy(color = Palette.Ink2),
                    )
                }
            }
        }
    }
    DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
        DropdownMenuItem(
            text = { Text("Delete", style = Look.body.copy(color = Palette.Error)) },
            onClick = {
                menu = false
                onDelete()
            },
        )
    }
    }
    }
}

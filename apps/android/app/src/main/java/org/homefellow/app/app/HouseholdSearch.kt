package org.homefellow.app.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.focus.focusRequester
import org.homefellow.app.design.ReadableColumn
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.homefellow.app.AppTab
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.home.HouseholdMatches
import org.homefellow.app.home.lookupRead
import org.homefellow.app.home.searchHousehold
import org.homefellow.app.design.AppCard
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PersonAvatar

private fun entityTypeLabel(entityType: String, kind: String?): String = when (entityType.lowercase()) {
    "person" -> if (kind == "child") "Child" else "Person"
    "animal" -> kind?.replaceFirstChar { it.uppercase() } ?: "Pet"
    "vehicle" -> kind?.replaceFirstChar { it.uppercase() } ?: "Vehicle"
    "appliance" -> kind?.replaceFirstChar { it.uppercase() } ?: "At home"
    "provider" -> kind?.replaceFirstChar { it.uppercase() } ?: "Helper"
    else -> kind?.replaceFirstChar { it.uppercase() } ?: entityType.replaceFirstChar { it.uppercase() }
}

/**
 * Search from Today's toolbar (and All to-dos'): anyone and anything in the home (`find`), and open to-dos and events
 * by title, as the iPhone's (`PlaceSearch`, `HomeSearchResults`).
 */
@Composable
fun HouseholdSearch(
    state: HomeState,
    model: HomeModel,
    onDismiss: () -> Unit,
    onOpenEntity: (String) -> Unit,
    underneath: @Composable () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    val request = remember(model, query, state.coreRevision) { Any() }
    var result by remember(request) { mutableStateOf<HouseholdMatches?>(null) }
    val hits = result?.hits.orEmpty()
    val todos = result?.calendar?.todos.orEmpty()
    val events = result?.calendar?.events.orEmpty()
    val peopleById = remember(state.people) { state.people.associateBy { it.id } }

    LaunchedEffect(request) {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return@LaunchedEffect
        delay(120)
        result = lookupRead {
            model.core().searchHousehold(state.today(), state.timeZone, trimmed)
        }.getOrElse { HouseholdMatches(failed = true) }
    }

    // As the iPhone's search: the field shows under the bar, the place stays below it until something is typed, and
    // then what's found takes its place; Cancel puts it back.
    Column(Modifier.fillMaxSize().background(Palette.Cream)) {
        Row(
            Modifier.fillMaxWidth().background(Palette.Cream).statusBarsPadding()
                .padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = {
                        Text(org.homefellow.app.today.TodaySearch.prompt(state.household), style = Look.body.copy(color = Palette.Ink3))
                    },
                    leadingIcon = { Icon(Icons.Outlined.Search, contentDescription = null, tint = Palette.Ink2) },
                    trailingIcon = if (query.isNotEmpty()) {
                        {
                            IconButton(onClick = { query = "" }) {
                                Icon(Icons.Filled.Close, contentDescription = "Clear", tint = Palette.Ink2)
                            }
                        }
                    } else {
                        null
                    },
                    singleLine = true,
                    modifier = Modifier.weight(1f).focusRequester(focus),
                )
                TextButton(onClick = onDismiss) { Text("Cancel", style = Look.heading.copy(color = Palette.Accent)) }
        }
        Box(Modifier.fillMaxWidth().weight(1f)) {
            if (query.isBlank()) {
                underneath()
            } else {
                ReadableColumn(
                    modifier = Modifier.fillMaxSize().navigationBarsPadding().padding(top = 8.dp, bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                when {
                    query.isBlank() -> Unit
                    // While it searches nothing more is said (no extra lines on Android).
                    result == null -> Unit
                    hits.isEmpty() && todos.isEmpty() && events.isEmpty() -> {
                        Text(
                            text = when {
                                result?.failed == true -> "Couldn’t search saved items. Try again"
                                result?.calendar?.partial == true -> "Some calendar results are missing. Try again"
                                else -> org.homefellow.app.today.TodaySearch.nothing(query)
                            },
                            style = Look.lead,
                        )
                    }
                    else -> {
                        AppCard {
                            LazyColumn(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .weight(1f, fill = false),
                            ) {
                                itemsIndexed(hits, key = { _, h -> h.id }) { idx, hit ->
                                    val person = peopleById[hit.id]
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(10.dp))
                                            .clickable { onOpenEntity(hit.id) }
                                            .padding(vertical = 10.dp, horizontal = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                    ) {
                                        PersonAvatar(
                                            id = hit.id,
                                            name = hit.name,
                                            picture = person?.picture,
                                            colour = person?.colour,
                                            size = 34.dp,
                                        )
                                        Column(Modifier.weight(1f)) {
                                            Text(
                                                text = hit.name,
                                                style = Look.item,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            // The iPhone's line: "No longer here" for one who's gone.
                                            val subtitle = if (hit.gone) "No longer here" else buildString {
                                                append(entityTypeLabel(hit.entityType.wire, hit.kind))
                                                if (hit.matched.isNotBlank() && !hit.matched.equals(hit.name, ignoreCase = true)) {
                                                    append(" · ")
                                                    append(hit.matched)
                                                }
                                            }
                                            Text(
                                                text = subtitle,
                                                style = Look.small,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        Icon(
                                            imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                            contentDescription = null,
                                            tint = Palette.Ink3,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                    if (idx < hits.lastIndex) {
                                        HorizontalDivider(color = Palette.Line)
                                    }
                                }
                                if (todos.isNotEmpty()) {
                                    item(key = "todos-heading") {
                                        Text("To-dos", style = Look.heading, modifier = Modifier.padding(top = 12.dp, bottom = 4.dp))
                                    }
                                    itemsIndexed(todos, key = { _, t -> "todo-${t.id}" }) { _, t ->
                                        Column(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clickable {
                                                    onDismiss()
                                                    model.navigation.openTodoOnToday(t.id)
                                                }
                                                .padding(vertical = 10.dp, horizontal = 4.dp),
                                        ) {
                                            Text(t.title, style = Look.item)
                                            org.homefellow.app.today.TodoWords.line(t, today = state.today())?.let {
                                                Text(it, style = Look.body.copy(color = Palette.Ink2))
                                            }
                                        }
                                        HorizontalDivider(color = Palette.Line)
                                    }
                                }
                                if (events.isNotEmpty()) {
                                    item(key = "events-heading") {
                                        Text("Events", style = Look.heading, modifier = Modifier.padding(top = 12.dp, bottom = 4.dp))
                                    }
                                    itemsIndexed(events, key = { _, e -> "event-${e.id}" }) { _, e ->
                                        Column(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clickable {
                                                    onDismiss()
                                                    model.navigation.navigateToTab(org.homefellow.app.AppTab.Today)
                                                    org.homefellow.app.today.TodayNav.pendingEvent =
                                                        org.homefellow.app.today.EventSheetTarget(e.event, e.occurrence)
                                                }
                                                .padding(vertical = 10.dp, horizontal = 4.dp),
                                        ) {
                                            Text(e.title.orEmpty(), style = Look.item)
                                            Text(
                                                org.homefellow.app.today.TodaySearch.whenLine(e, state.today()),
                                                style = Look.body.copy(color = Palette.Ink2, fontFeatureSettings = "tnum"),
                                            )
                                        }
                                        HorizontalDivider(color = Palette.Line)
                                    }
                                }
                            }
                        }
                    }
                }
                }
            }
        }
    }
}

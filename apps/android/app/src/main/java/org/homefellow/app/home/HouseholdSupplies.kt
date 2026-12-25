package org.homefellow.app.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.AddShoppingCart
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Edit
import androidx.compose.material.icons.outlined.LocationOn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.SupplyOrder
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.homefellow.app.HomeModel
import org.homefellow.app.family.ListSummary
import org.homefellow.app.family.ListsActions
import org.homefellow.app.family.NewListSheet

@Composable
internal fun SupplyCard(
    model: HomeModel,
    page: HomeEntityPageData,
    supply: HouseholdSupply,
    listsEnabled: Boolean,
    edit: (HomeDetail) -> Unit,
    log: (String) -> Unit,
) {
    var shopping by remember(page.id, listsEnabled) { mutableStateOf<SupplyOrder?>(null) }
    SupplyFields(page, supply, listsEnabled, edit, log) { shopping = it }
    shopping?.let { SupplyPicker(model, it) { shopping = null } }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SupplyFields(
    page: HomeEntityPageData,
    supply: HouseholdSupply,
    listsEnabled: Boolean,
    edit: (HomeDetail) -> Unit,
    log: (String) -> Unit,
    shop: (SupplyOrder) -> Unit,
) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val details = page.typed + page.typedUnfilled
    val part = details.firstOrNull { it.id == supply.detail } ?: return
    val location = details.firstOrNull { it.id == supply.locationDetail }
    val order = supply.order(page.id)?.takeIf { listsEnabled }
    PageActionCard(supply.label) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .combinedClickable(role = Role.Button, onClickLabel = "Edit " + supply.label, onClick = { edit(part) },
                    onLongClickLabel = "Copy " + supply.label,
                    onLongClick = part.valueText?.let { value -> { copyText(context, value) } }),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val prompt = if (part.id == "filter_size") "Add filter size" else "Add filter code"
            Text(part.valueText ?: prompt, style = Look.item, modifier = Modifier.weight(1f))
            Icon(Icons.Outlined.Edit, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(18.dp))
        }
        if (location != null) {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .combinedClickable(role = Role.Button, onClickLabel = "Edit filter location", onClick = { edit(location) },
                        onLongClickLabel = "Copy filter location",
                        onLongClick = location.valueText?.let { value -> { copyText(context, value) } }),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(Icons.Outlined.LocationOn, contentDescription = null, tint = Palette.Ink2, modifier = Modifier.size(18.dp))
                Column(Modifier.weight(1f)) {
                    if (location.valueText != null) Text("Filter location", style = Look.small)
                    Text(location.valueText ?: "Add filter location", style = Look.body)
                }
            }
        }
        supply.lastChange(page.service)?.let { Text(it, style = Look.small, modifier = Modifier.padding(bottom = 8.dp)) }
        if (order != null || supply.work != null) {
            HorizontalDivider(color = Palette.Line)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (order != null) {
                    TextButton(onClick = { shop(order) }, modifier = Modifier.semantics {
                        contentDescription = "Add " + supply.label.lowercase() + " to a list"
                    }) {
                        Icon(Icons.Outlined.AddShoppingCart, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Add to list")
                    }
                }
                if (supply.work != null) {
                    TextButton(onClick = { log(supply.work) }, modifier = Modifier.semantics {
                        contentDescription = "Log " + supply.label.lowercase() + " change"
                    }) {
                        Icon(Icons.Outlined.CheckCircle, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Log change")
                    }
                }
            }
        }
    }
}

@Composable
private fun SupplyPicker(model: HomeModel, order: SupplyOrder, dismiss: () -> Unit) {
    var targets by remember { mutableStateOf<List<ListSummary>?>(null) }
    var creating by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    var refresh by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(refresh) {
        try {
            targets = ListsActions.loadLists(model)
        } catch (_: Exception) {
            failure = "Couldn’t open Lists. Try again."
        }
    }
    if (creating) {
        NewListSheet(model, onDismiss = { creating = false }, onCreated = {
            creating = false
            failure = null
            refresh++
        })
        return
    }
    AlertDialog(
        onDismissRequest = { if (!saving) dismiss() },
        title = { Text("Add to list") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(order.item, style = Look.item, modifier = Modifier.padding(bottom = 12.dp))
                val choices = targets
                if (choices == null && failure == null) CircularProgressIndicator()
                if (choices != null) {
                    if (choices.isEmpty()) Text("Create a list, then choose it here.")
                    for (list in choices) {
                        TextButton(modifier = Modifier.fillMaxWidth(), enabled = !saving, onClick = {
                            if (saving) return@TextButton
                            saving = true
                            scope.launch {
                                try {
                                    val entry = model.maintenance(MaintenanceAction.restock(order, list.id)).entry
                                    if (entry == null) model.showToast("Already on " + list.name)
                                    else model.showUndo("Added to " + list.name) { ListsActions.undo(model, entry) }
                                    dismiss()
                                } catch (e: CancellationException) {
                                    throw e
                                } catch (e: Exception) {
                                    if (e is CoreRefusal && e.refusalCode == RefusalCode.OutOfRange) {
                                        failure = "This supply or Lists has changed. Close this sheet and check the item again."
                                    } else {
                                        failure = "Couldn’t add the item. Choose a list and try again."
                                        refresh++
                                    }
                                } finally {
                                    saving = false
                                }
                            }
                        }) { Text(list.name + if (list.isPrivate) " · Private" else "") }
                    }
                    TextButton(enabled = !saving, onClick = { creating = true }) { Text("New list") }
                } else if (failure != null) {
                    TextButton(onClick = { failure = null; refresh++ }) { Text("Try again") }
                }
                failure?.let { Text(it, color = MaterialTheme.colorScheme.error) }
            }
        },
        confirmButton = { TextButton(enabled = !saving, onClick = dismiss) { Text("Cancel") } },
    )
}

package org.homefellow.app.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Space
import org.homefellow.app.HomeModel
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/**
 * "Put two people together" (iOS `MergePersonSheet`): a duplicate of this person, chosen from the
 * household's people, moves onto this page in one change; the note says "Put together as Sam" with Undo.
 */
@Composable
internal fun MergePersonSheet(
    model: HomeModel,
    target: HomeEntityPageData,
    others: List<HomeEntitySummary>,
    onDone: () -> Unit,
    onDismiss: () -> Unit,
) {
    var duplicate by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }

    fun merge() {
        val from = duplicate ?: return
        if (busy) return
        busy = true
        failure = null
        model.mergePeople(
            from, target.id, MergePeople.done(target.name),
            onSaved = onDone,
            onRefused = { failure = homeFailure(it); busy = false },
        )
    }

    ModalSheetOverlay(onDismiss = onDismiss) {
        AppSheetContainer(
            title = "Put two people together", dismissLabel = "Cancel",
            onDismiss = onDismiss,
            saveLabel = if (busy) "Saving…" else "Put together",
            saveEnabled = duplicate != null && !busy,
            onSave = ::merge,
        ) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(MergePeople.explain(target.name), style = Look.body.copy(color = Palette.Ink2))
                Text("The same person as", style = Look.heading.copy(color = Palette.Ink2))
                Surface(shape = RoundedCornerShape(20.dp), color = Palette.White, modifier = Modifier.fillMaxWidth()) {
                    Column {
                        others.forEach { p ->
                            Row(
                                modifier = Modifier.fillMaxWidth().heightIn(min = Space.tapTarget + 4.dp).clickable { duplicate = p.id }.padding(horizontal = 14.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                HomeEntityAvatar(entity = p, size = 32.dp)
                                Text(p.name, style = Look.item, modifier = Modifier.weight(1f))
                                if (duplicate == p.id) Icon(Icons.Filled.Check, contentDescription = "Chosen", tint = Palette.Ink)
                            }
                        }
                    }
                }
                failure?.let { Text(it, style = Look.small.copy(color = Palette.Error)) }
            }
        }
    }
}

package org.homefellow.app.ask

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.SheetScrim

/**
 * Inline Draft Action Cards for Ask V1 write proposals (ADR 008) on Android.
 * Matches Homefellow's design system: quiet surface with 1dp hairline border, one Sun primary
 * confirm button, and quiet hairline secondary Edit / Cancel / Undo buttons.
 */
@Composable
internal fun AskProposalsStack(
    proposals: List<AskProposal>,
    onConfirm: (proposalId: String, editedPayload: AskCardEdit?) -> Unit,
    onConfirmAll: () -> Unit,
    onDismiss: (proposalId: String) -> Unit,
    onUndo: (proposalId: String) -> Unit,
) {
    if (proposals.isEmpty()) return
    val pendingCount = proposals.count { it.status.isPending }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 4.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (pendingCount >= 2) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "$pendingCount changes ready",
                    style = Look.small.copy(color = Palette.Ink2),
                )
                PrimarySunButton(
                    text = "Confirm all",
                    onClick = onConfirmAll,
                    compact = true,
                )
            }
        }
        proposals.forEach { proposal ->
            AskProposalCard(
                proposal = proposal,
                onConfirm = { edited -> onConfirm(proposal.id, edited) },
                onDismiss = { onDismiss(proposal.id) },
                onUndo = { onUndo(proposal.id) },
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AskProposalCard(
    proposal: AskProposal,
    onConfirm: (AskCardEdit?) -> Unit,
    onDismiss: () -> Unit,
    onUndo: () -> Unit,
) {
    var editing by remember(proposal) { mutableStateOf(false) }

    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = Palette.Cream,
        border = BorderStroke(1.dp, Palette.Line),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = proposal.domainLabel,
                    style = Look.small.copy(color = Palette.Ink2),
                )
                when (val st = proposal.status) {
                    is AskProposalStatus.Pending -> Unit
                    is AskProposalStatus.Applied -> Surface(
                        shape = RoundedCornerShape(50),
                        color = Palette.SunPale,
                    ) {
                        Text(
                            text = if (st.auto) "Added" else "Saved",
                            style = Look.small.copy(color = Palette.FixedInk),
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp),
                        )
                    }
                    AskProposalStatus.Dismissed -> Text(
                        text = "Cancelled",
                        style = Look.small.copy(color = Palette.Ink3),
                    )
                    AskProposalStatus.Undone, AskProposalStatus.Unavailable -> Text(
                        text = if (st == AskProposalStatus.Undone) "Undone" else "Unavailable",
                        style = Look.small.copy(color = Palette.Ink3),
                    )
                }
            }

            Text(
                text = proposal.title,
                style = Look.item.copy(color = Palette.Ink),
            )

            if (proposal.details.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    proposal.details.forEachIndexed { idx, row ->
                        if (idx > 0) HorizontalDivider(color = Palette.Line)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                text = row.label,
                                style = Look.small.copy(color = Palette.Ink2),
                                modifier = Modifier.widthIn(min = 72.dp),
                            )
                            Text(
                                text = row.value,
                                style = Look.small.copy(color = Palette.Ink),
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }

            when (val st = proposal.status) {
                AskProposalStatus.Pending -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        PrimarySunButton(
                            text = proposal.confirmLabel,
                            onClick = { onConfirm(null) },
                            compact = true,
                        )
                        if (proposal.canEdit) {
                            QuietOutlineButton(
                                text = "Edit",
                                onClick = { editing = true },
                            )
                        }
                        Spacer(Modifier.weight(1f))
                        TextButton(onClick = onDismiss) {
                            Text("Cancel", style = Look.small.copy(color = Palette.Ink2))
                        }
                    }
                }
                is AskProposalStatus.Applied -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = if (st.auto) "Saved automatically" else "Saved to your home",
                            style = Look.small.copy(color = Palette.Ink2),
                        )
                        if (st.entryId.isNotBlank()) {
                            QuietOutlineButton(
                                text = "Undo",
                                onClick = onUndo,
                            )
                        }
                    }
                }
                AskProposalStatus.Dismissed, AskProposalStatus.Undone, AskProposalStatus.Unavailable -> Unit
            }
        }
    }

    if (editing && proposal.canEdit) {
        AskProposalEditSheet(
            proposal = proposal,
            onDismiss = { editing = false },
            onConfirm = { edits ->
                editing = false
                onConfirm(edits)
            },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AskProposalEditSheet(
    proposal: AskProposal,
    onDismiss: () -> Unit,
    onConfirm: (AskCardEdit) -> Unit,
) {
    var values by remember(proposal) { mutableStateOf(emptyMap<AskCardField, String>()) }
    val edit = AskCardEdit.from(proposal.fields, values)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = Palette.Sheet,
        scrimColor = SheetScrim.color(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Edit change", style = Look.lead.copy(color = Palette.Ink))
            for (field in proposal.fields) {
                OutlinedTextField(
                    value = values[field] ?: field.initial,
                    onValueChange = { values = values + (field to it) },
                    label = { Text(field.prompt) },
                    singleLine = field.kind != AskCardField.Kind.Items && field.kind != AskCardField.Kind.Multiline,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                QuietOutlineButton(text = "Cancel", onClick = onDismiss)
                Spacer(Modifier.weight(1f))
                PrimarySunButton(
                    // An item count on the original card may no longer apply.
                    text = if (proposal.fields.any { it.kind == AskCardField.Kind.Items }) "Confirm" else proposal.confirmLabel,
                    compact = true,
                    enabled = edit != null,
                    onClick = { if (edit != null) onConfirm(edit) },
                )
            }
        }
    }
}

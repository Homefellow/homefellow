package org.homefellow.app.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ensureActive
import org.homefellow.app.HomeModel
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette

/** One picker for Add and Edit. Retain the controls while the due day updates,
 * and display the answer only for the month and person that requested it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun RegistrationPicker(
    model: HomeModel,
    today: LocalDate,
    expires: String?,
    open: Boolean,
    adding: String? = null,
    change: (String?) -> Unit,
) {
    val member by model.state.collectAsState()
    val owner = member.accessRevision
    var yearOnly by rememberSaveable(owner, today) { mutableStateOf<Int?>(null) }
    if (!open && expires == null) return
    var attempt by remember { mutableIntStateOf(0) }
    var answer by remember(owner, today) { mutableStateOf<Pair<String?, RegistrationPlan>?>(null) }
    var unavailable by remember(owner, today, expires, attempt) { mutableStateOf(false) }
    LaunchedEffect(owner, today, expires, attempt) {
        try {
            val plan = model.read(HomeRequests.planRegistration(today, expires))
            ensureActive()
            if (owner == model.state.value.accessRevision) answer = expires to plan
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            unavailable = true
        }
    }
    val result = answer
    if (unavailable) {
        TextButton(onClick = { attempt++ }) { Text("Try registration dates again") }
        return
    }
    if (result == null) {
        Text("Checking registration dates", style = Look.small)
        return
    }
    val plan = result.second
    val editing = adding == null
    val current = RegistrationSelection(expires, yearOnly)
    fun update(next: RegistrationSelection) {
        yearOnly = next.yearOnly
        change(next.value)
    }
    if (open) {
        if (!editing) Text("Choosing a month adds a to-do two weeks before the end of that month.", style = Look.body.copy(color = Palette.Ink2))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            plan.months.forEach { option ->
                val active = current.month == option.month
                QuestionChoiceCapsule(
                    label = HomeWords.monthName(option.month).take(3),
                    chosen = active,
                    enabled = editing || active || current.year?.let(option::accepts) != false,
                    onClick = { update(current.choose(option)) },
                )
            }
        }
        if (!editing || current.month != null || current.year != null) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                plan.years.forEach { year ->
                    QuestionChoiceCapsule(
                        label = year.toString(), chosen = current.year == year,
                        enabled = !editing || current.month != null,
                        onClick = { update(current.choose(year, plan, editing)) },
                    )
                }
                if (current.year != null) QuestionChoiceCapsule(label = "Clear", onClick = { update(RegistrationSelection(null)) })
            }
        }
    }
    if (result.first == expires && plan.due != null) {
        if (adding != null) {
            val (title, line) = VehicleRegistration.line(adding, plan.due)
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("$title:", style = Look.item)
                Text(line, style = Look.small)
            }
        } else {
            Text("Renewal to-do on ${HomeFormatter.formatPartialDate(plan.due.toString())}.", style = Look.small)
        }
    }
}

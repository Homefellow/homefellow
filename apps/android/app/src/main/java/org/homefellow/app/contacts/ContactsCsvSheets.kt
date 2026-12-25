package org.homefellow.app.contacts

import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.refusalCode
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.home.launchExternalIntent
import org.homefellow.app.share.CsvText

/** The kinds of file the picker offers for an import. */
internal val CSV_TYPES = arrayOf("text/csv", "text/comma-separated-values", "text/tab-separated-values", "text/plain")

/**
 * A file chosen to import: its name (the preview's first heading) and its text, or, for one that can't be brought in,
 * the words why, which the preview says in place of its rows.
 */
data class CsvFile(val name: String, val csv: String?, val failure: String? = null) {
    companion object {
        /**
         * A file's bytes read the same way on every app ([CsvText]), and refused, as the core would, when its text is
         * more than 1 MB of UTF-8: the same rule whether it was Windows Latin or UTF-8 on the disk.
         */
        fun of(name: String, bytes: ByteArray?): CsvFile {
            if (bytes == null) return CsvFile(name, null, ContactsWords.FILE_UNREADABLE)
            val text = CsvText.decode(bytes)
            return if (ContactsWords.tooBig(text)) CsvFile(name, null, ContactsWords.FILE_TOO_LONG) else CsvFile(name, text)
        }
    }
}

/** The most raw bytes read of a file: past it, its text is past the core's 1 MB in any of the ways it's read. */
private const val MAX_RAW_BYTES = 4 shl 20

/** A picked file's bytes (null when it can't be opened); [MAX_RAW_BYTES] + 1 at most, which is then too big. */
private fun readBytes(context: Context, uri: Uri): ByteArray? = runCatching {
    context.contentResolver.openInputStream(uri)?.use { input ->
        val buffer = ByteArray(MAX_RAW_BYTES + 1)
        var read = 0
        while (read < buffer.size) {
            val n = input.read(buffer, read, buffer.size - read)
            if (n < 0) break
            read += n
        }
        buffer.copyOf(read)
    }
}.getOrNull()

/** A picked file's name as the system gives it (`Riveras cards.csv`). */
private fun fileName(context: Context, uri: Uri): String = runCatching {
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
        if (c.moveToFirst()) c.getString(0) else null
    }
}.getOrNull() ?: uri.lastPathSegment?.substringAfterLast('/') ?: "address-book.csv"

/**
 * The system's file picker for a CSV (or tab-separated, or plain text) file: [onPicked] gets it read, or the words
 * why it can't be brought in, for the preview to say.
 */
@Composable
fun rememberCsvPicker(onPicked: (CsvFile) -> Unit): () -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val file = withContext(Dispatchers.IO) { CsvFile.of(fileName(context, uri), readBytes(context, uri)) }
            onPicked(file)
        }
    }
    return { launcher.launch(CSV_TYPES) }
}

/**
 * What importing a file would do, before it does it: how many households are new, to update, already here,
 * removed before, can't be added and missing an address; each column and the field it's read as (a choice, asked
 * again on change); a tag for everyone; the year's card list; bringing back removed households; every row. Then
 * **Import**.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ContactsImportSheet(
    calls: ContactsCalls,
    file: CsvFile,
    year: String,
    onDismiss: () -> Unit,
    onImported: (CsvImported) -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    var request by remember(file) { mutableStateOf(CsvImportRequest(csv = file.csv.orEmpty())) }
    var putOnYear by remember { mutableStateOf(false) }
    var reviewed by remember(file, calls) { mutableStateOf<ContactImport?>(null) }
    var failure by remember(file, calls) { mutableStateOf(file.failure) }
    var refresh by remember(file, calls) { mutableIntStateOf(0) }
    var importing by remember(file, calls) { mutableStateOf(false) }

    val asked = request.copy(year = if (putOnYear) year else null)
    LaunchedEffect(asked, calls, refresh) {
        if (file.csv == null) return@LaunchedEffect
        val previous = reviewed?.file
        if (previous != null && previous.defaultTag != asked.defaultTag) delay(300L)
        try {
            val preview = calls.previewCsv(asked)
            ensureActive()
            reviewed = ContactImport(asked, preview)
            if (refresh == 0 || previous != null) failure = null
            if (preview.revision == null) failure = "Couldn’t check the preview. Open the file again."
        } catch (e: CoreRefusal) {
            ensureActive()
            reviewed = null
            failure = ContactsWords.fileRefusal(e)
        }
    }

    val current = reviewed?.preview
    val delivery = reviewed?.delivery(asked)
    val canImport = !importing && delivery != null

    fun import() {
        if (importing || delivery == null) return
        importing = true
        scope.launch {
            failure = null
            try {
                val saved = calls.importCsv(delivery)
                reviewed = null
                onImported(saved)
            } catch (e: CoreRefusal) {
                failure = ContactsWords.fileRefusal(e)
                if (e.refusalCode == RefusalCode.RecordChanged) {
                    reviewed = null
                    refresh++
                }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                failure = ContactsWords.COULDNT_SAVE
            } finally {
                importing = false
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            title = ContactsWords.IMPORT_TITLE,
            onDismiss = onDismiss,
            dismissLabel = ContactsWords.CANCEL,
            modifier = Modifier
                .navigationBarsPadding()
                .imePadding(),
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                contentPadding = PaddingValues(bottom = 12.dp),
            ) {
                item(key = "counts") {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        // The file's name first, as the iPhone's sheet heads it, then what an import would do.
                        Text(file.name, style = Look.heading.copy(color = Palette.Ink2), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        when {
                            current != null -> Text(ContactsWords.counts(current.counts), style = Look.body)
                            failure == null -> Text(ContactsWords.CATCHING_UP, style = Look.small)
                        }
                        failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                    }
                }

                if (current != null) {
                    item(key = "columns_heading") {
                        Text(ContactsWords.COLUMNS, style = Look.heading.copy(color = Palette.Ink2))
                    }
                    items(current.columns, key = { "column_${it.column}" }) { column ->
                        ChoiceField(
                            label = column.header.ifBlank { ContactsWords.column(column.column) },
                            value = column.field,
                            options = listOf<Pair<CsvField?, String>>(null to ContactsWords.LEAVE_OUT) +
                                CsvField.entries.map { it to it.title },
                            onSelect = { field -> request = request.choosing(column, field) },
                            enabled = !importing,
                        )
                    }
                    if (!current.hasLabel) {
                        item(key = "no_label") {
                            Text(ContactsWords.NO_LABEL_COLUMN, style = Look.small)
                        }
                    }
                }

                if (file.csv != null) item(key = "options") {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Spacer(Modifier.height(4.dp))
                        OutlinedTextField(
                            value = request.defaultTag.orEmpty(),
                            onValueChange = { request = request.copy(defaultTag = it) },
                            label = { Text(ContactsWords.TAG_EVERYONE) },
                            placeholder = { Text(ContactsWords.TAG_EXAMPLE, style = Look.body.copy(color = Palette.Ink3)) },
                            singleLine = true,
                            textStyle = Look.body,
                            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None),
                            shape = RoundedCornerShape(12.dp),
                            colors = org.homefellow.app.design.fieldColors(),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        CheckRow(
                            text = ContactsWords.putOnYearList(year),
                            checked = putOnYear,
                            onChange = { putOnYear = it },
                        )
                        if ((current?.counts?.previouslyRemoved ?: 0) > 0 || request.restoreRemoved) {
                            CheckRow(
                                text = ContactsWords.BRING_BACK,
                                checked = request.restoreRemoved,
                                onChange = { request = request.copy(restoreRemoved = it) },
                            )
                        }
                    }
                }

                if (current != null && current.rows.isNotEmpty()) {
                    item(key = "rows_heading") {
                        Text(ContactsWords.IN_THE_FILE, style = Look.heading.copy(color = Palette.Ink2))
                    }
                    items(current.rows, key = { "row_${it.row}" }) { row -> PreviewRow(row) }
                }

                if (file.csv != null) item(key = "import") {
                    PrimarySunButton(
                        text = if (importing) ContactsWords.IMPORTING else ContactsWords.IMPORT_TITLE,
                        enabled = canImport,
                        onClick = ::import,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 6.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun CheckRow(text: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Checkbox(
            checked = checked,
            onCheckedChange = onChange,
            colors = CheckboxDefaults.colors(checkedColor = Palette.Accent, checkmarkColor = Palette.OnAccent),
        )
        Text(text, style = Look.body, modifier = Modifier.weight(1f))
    }
}

@Composable
private fun PreviewRow(row: CsvRow) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = Palette.White,
        border = BorderStroke(1.dp, Palette.Line),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = row.label ?: ContactsWords.NO_NAME,
                    style = Look.item,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = ContactsWords.status(row.status),
                    style = Look.small.copy(color = if (row.status == RowStatus.Invalid) Palette.Error else Palette.Ink2),
                )
            }
            // Where it is ("Springfield, IL"), as the list says it.
            listOfNotNull(row.fields["city"].clean(), row.fields["region"].clean()).joinToString(", ").clean()?.let {
                Text(it, style = Look.body.copy(color = Palette.Ink2), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (row.status == RowStatus.Update) {
                ContactsWords.changes(row.changes)?.let { Text(it, style = Look.small) }
            }
            if (row.problems.isNotEmpty()) {
                Text(row.problems.joinToString(" · ", transform = ContactsWords::problem), style = Look.small.copy(color = Palette.Error))
            } else {
                ContactsWords.missing(row.missingAddress)?.let { Text(it, style = Look.small) }
            }
        }
    }
}

/**
 * Exporting a file for a printer or another app, with the iPhone's choices and defaults so the same taps write the
 * same file: its shape (Shutterfly to begin, Minted, Avery labels (5160), Everything), who's in it (everyone or a
 * tag), the card list (any, or a year's), only complete addresses (on to begin); then **Save** (the system's save
 * screen) or **Share**.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun ContactsExportSheet(
    calls: ContactsCalls,
    tags: List<String>,
    years: List<String>,
    onDismiss: () -> Unit,
    onToast: (String) -> Unit,
) {
    val context = LocalContext.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val scope = rememberCoroutineScope()
    var format by remember { mutableStateOf(CsvExportRequest().format) }
    var tag by remember { mutableStateOf<String?>(null) }
    var year by remember { mutableStateOf<String?>(null) }
    var onlyComplete by remember { mutableStateOf(CsvExportRequest().onlyComplete) }
    var exported by remember { mutableStateOf<Pair<CsvExportRequest, CsvExported>?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }

    val request = CsvExportRequest(format = format, tag = tag, year = year, onlyComplete = onlyComplete)
    LaunchedEffect(request) {
        try {
            exported = request to calls.exportCsv(request)
            failure = null
        } catch (e: CoreRefusal) {
            failure = ContactsWords.exportRefusal(e)
        }
    }
    val file = exported?.takeIf { it.first == request }?.second

    val saveLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        val ready = file
        if (uri == null || ready == null) return@rememberLauncherForActivityResult
        scope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(uri)?.use { it.write(ready.csv.toByteArray(Charsets.UTF_8)) }
                        ?: error("unwritable")
                }.isSuccess
            }
            if (ok) {
                onToast(ContactsWords.savedHouseholds(ready.rows))
                onDismiss()
            } else {
                failure = ContactsWords.EXPORT_FAILED
            }
        }
    }

    fun share(ready: CsvExported) {
        scope.launch {
            val uri = withContext(Dispatchers.IO) { runCatching { shareableFile(context, ready) }.getOrNull() }
            if (uri == null) {
                failure = ContactsWords.EXPORT_FAILED
                return@launch
            }
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/csv"
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(Intent.EXTRA_SUBJECT, ready.format.fileName)
                clipData = ClipData.newRawUri(ready.format.fileName, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            launchExternalIntent(context, Intent.createChooser(send, null))
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Palette.Cream,
        scrimColor = SheetScrim.color(),
        dragHandle = null,
    ) {
        AppSheetContainer(
            title = ContactsWords.EXPORT,
            onDismiss = onDismiss,
            modifier = Modifier.navigationBarsPadding(),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(ContactsWords.FORMAT, style = Look.heading.copy(color = Palette.Ink2))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ExportFormat.entries.forEach { f ->
                        ContactsChip(text = f.title, selected = f == format, onClick = { format = f })
                    }
                }
                ChoiceField(
                    label = ContactsWords.WHO,
                    value = tag,
                    options = listOf<Pair<String?, String>>(null to ContactsWords.EVERYONE) +
                        tags.map { it to ContactsWords.tagName(it) },
                    onSelect = { tag = it },
                )
                ChoiceField(
                    label = ContactsWords.CARD_LIST,
                    value = year,
                    options = listOf<Pair<String?, String>>(null to ContactsWords.ANY) +
                        years.map { it to ContactsWords.onYearList(it) },
                    onSelect = { year = it },
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(ContactsWords.ONLY_COMPLETE, style = Look.body, modifier = Modifier.weight(1f))
                    Switch(
                        checked = onlyComplete,
                        onCheckedChange = { onlyComplete = it },
                        colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
                    )
                }
                file?.let { Text(ContactsWords.exported(it), style = Look.small) }
                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PrimarySunButton(
                        text = ContactsWords.SAVE,
                        enabled = file != null,
                        onClick = { file?.let { saveLauncher.launch(it.format.fileName) } },
                        modifier = Modifier.weight(1f),
                    )
                    QuietOutlineButton(
                        text = ContactsWords.SHARE,
                        enabled = file != null,
                        onClick = { file?.let(::share) },
                        modifier = Modifier.weight(1f),
                    )
                }
                Spacer(Modifier.height(4.dp))
            }
        }
    }
}

/** Writes [file] where the app's FileProvider shares from (`cacheDir/exports/`) and returns its content URI. */
private fun shareableFile(context: Context, file: CsvExported): Uri {
    val folder = File(context.cacheDir, "exports").apply { mkdirs() }
    val out = File(folder, file.format.fileName)
    out.writeText(file.csv, Charsets.UTF_8)
    return FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", out)
}

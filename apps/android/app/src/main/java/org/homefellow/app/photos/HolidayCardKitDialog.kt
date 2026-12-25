package org.homefellow.app.photos

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.contacts.ContactsCalls
import org.homefellow.app.contacts.ContactsChip
import org.homefellow.app.contacts.ContactsTextField
import org.homefellow.app.contacts.CsvExportRequest
import org.homefellow.app.contacts.CsvExported
import org.homefellow.app.contacts.ExportFormat
import org.homefellow.app.contacts.contactsDoor
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.design.AppSheetContainer
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.design.PrimarySunButton
import org.homefellow.app.design.QuietOutlineButton
import org.homefellow.app.design.SheetScrim
import org.homefellow.app.home.launchExternalIntent

/**
 * Export card kit, from a holiday card collection: the winning photos (the most liked chosen to begin with, tapped to
 * choose others), a greeting, and the year's card list from the address book for Shutterfly, Minted, Avery labels or
 * with every column, only complete addresses if asked. **Save** writes `card-kit-2026.zip` with the system's save
 * screen; **Share** sends the files (`01-at-the-lake.jpg`, `recipients-shutterfly-2026.csv`, `card-notes.txt`) to
 * another app.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
internal fun HolidayCardKitDialog(
    model: HomeModel,
    state: HomeState,
    page: PhotoCollectionPage,
    contactsOn: Boolean,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val year = PhotosWords.cardYear(page.collection, state.today().year)
    val contacts = remember(model) { ContactsCalls(model.contactsDoor()) }
    // With the home library reachable here, a winner kept there goes in the kit as its original.
    val hub = state.hub?.takeIf { it.ready }
    val library = remember(model, hub) { hub?.let { HubPhotosCalls(model.photosDoor(), it) } }
    // The photos that can go in a kit: those with a proof here, in the collection's order (the most liked first).
    val choices = page.picksWithProof
    var chosen by remember(page.collection.id) {
        mutableStateOf(CardKit.defaultWinners(page.picks).toSet())
    }
    var greeting by remember { mutableStateOf("") }
    var addList by remember { mutableStateOf(contactsOn) }
    var format by remember { mutableStateOf(ExportFormat.Shutterfly) }
    var onlyComplete by remember { mutableStateOf(true) }
    var households by remember { mutableStateOf<Int?>(null) }
    var busy by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    // How many of the last kit's photos came from the home library at print size (the iPhone's line under the count).
    // The home library's originals, fetched as the choices change (each tried once), as the iPhone makes its kit
    // live: "2 at print size from the home library" counts what really came from the hub.
    val prints = remember(page.collection.id, library) {
        CardKitPrints(
            fetch = { asset -> library?.let { fetchOriginal(it, asset, originalsFolder(context)) } },
            proof = { pick ->
                pick.file?.let { file ->
                    runCatching { model.photoPath(file) }.getOrNull()?.let(::File)
                }
            },
        )
    }
    var printCount by remember { mutableIntStateOf(0) }
    LaunchedEffect(chosen, prints) {
        delay(300)
        prints.winners(choices.filter { it.id in chosen })
        printCount = prints.printCount
    }
    DisposableEffect(prints) {
        onDispose {
            prints.clear()
            originalsFolder(context).listFiles()?.forEach { it.delete() }
        }
    }

    LaunchedEffect(addList, format, onlyComplete, contactsOn) {
        households = if (contactsOn && addList) {
            runCatching { contacts.exportCsv(CsvExportRequest(format = format, year = year, onlyComplete = onlyComplete)).rows }.getOrNull()
        } else {
            null
        }
    }

    /**
     * The kit as chosen: each winner kept in the home library as its original, fetched now (for printing), else its
     * proof found on this phone; null (with words why) when it can't be made.
     */
    suspend fun plan(): CardKit? {
        val winners = prints.winners(choices.filter { it.id in chosen })
        if (winners.isEmpty()) {
            failure = PhotosWords.NOT_HERE_YET
            return null
        }
        var recipients: CsvExported? = null
        if (contactsOn && addList) {
            try {
                recipients = contacts.exportCsv(CsvExportRequest(format = format, year = year, onlyComplete = onlyComplete))
            } catch (e: CoreRefusal) {
                failure = PhotosWords.saveFailed(e)
                return null
            }
        }
        return CardKit.plan(year, winners, recipients, greeting, printCount = prints.printCount).also { printCount = it.printCount }
    }

    val saveZip = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            busy = true
            failure = null
            val kit = plan()
            val ok = kit != null && withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(uri)?.use { kit.writeZip(it) } ?: error("unwritable")
                }.isSuccess
            }
            busy = false
            if (kit != null && ok) {
                model.showToast(PhotosWords.kitSaved(kit.photoCount, kit.households))
                onDismiss()
            } else if (kit != null) {
                failure = PhotosWords.KIT_FAILED
            }
        }
    }

    fun share() {
        scope.launch {
            busy = true
            failure = null
            val kit = plan()
            val uris = kit?.let { withContext(Dispatchers.IO) { runCatching { shareableKit(context, it) }.getOrNull() } }
            busy = false
            if (kit == null) return@launch
            if (uris.isNullOrEmpty()) {
                failure = PhotosWords.KIT_FAILED
                return@launch
            }
            val send = Intent(Intent.ACTION_SEND_MULTIPLE).apply {
                type = "*/*"
                putParcelableArrayListExtra(Intent.EXTRA_STREAM, ArrayList(uris))
                putExtra(Intent.EXTRA_SUBJECT, page.collection.title)
                clipData = ClipData.newRawUri(kit.folderName, uris.first()).also { clip ->
                    uris.drop(1).forEach { clip.addItem(ClipData.Item(it)) }
                }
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
            title = PhotosWords.EXPORT_KIT,
            onDismiss = onDismiss,
            modifier = Modifier.navigationBarsPadding(),
        ) {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(PhotosWords.WINNING_PHOTOS, style = Look.heading.copy(color = Palette.Ink2))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    choices.forEach { pick ->
                        val on = pick.id in chosen
                        Box(
                            modifier = Modifier
                                .size(92.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .clickable { chosen = if (on) chosen - pick.id else chosen + pick.id }
                                .semantics {
                                    contentDescription = "${pick.caption ?: "Photo"}, ${PhotosWords.likes(pick.votes)}"
                                    selected = on
                                },
                        ) {
                            PhotoThumb(file = pick.file, side = 92.dp, elsewhere = pick.isElsewhere, modifier = Modifier.size(92.dp))
                            ChosenMark(on = on, modifier = Modifier.align(Alignment.TopEnd).padding(4.dp))
                            // Each choice shows its star count, as on the iPhone.
                            if (pick.votes > 0) {
                                Row(
                                    modifier = Modifier.align(Alignment.BottomStart).padding(4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Icon(Icons.Filled.Star, contentDescription = null, tint = Palette.White, modifier = Modifier.size(14.dp))
                                    Text(
                                        "${pick.votes}",
                                        style = Look.small.copy(color = Palette.White, shadow = Shadow(blurRadius = 4f)),
                                    )
                                }
                            }
                        }
                    }
                }
                ContactsTextField(
                    value = greeting,
                    onValueChange = { greeting = it },
                    label = PhotosWords.GREETING,
                    placeholder = PhotosWords.GREETING_EXAMPLE,
                    singleLine = false,
                    minLines = 2,
                    capitalization = KeyboardCapitalization.Sentences,
                )
                if (contactsOn) {
                    Text(PhotosWords.cardListHeading(year), style = Look.heading.copy(color = Palette.Ink2))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(PhotosWords.INCLUDE_CARD_LIST, style = Look.body, modifier = Modifier.weight(1f))
                        Switch(
                            checked = addList,
                            onCheckedChange = { addList = it },
                            colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
                        )
                    }
                    if (addList) {
                        Text(PhotosWords.ADDRESSES_FOR, style = Look.small)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            ExportFormat.entries.forEach { f ->
                                ContactsChip(text = f.title, selected = f == format, onClick = { format = f })
                            }
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(PhotosWords.ONLY_COMPLETE, style = Look.body, modifier = Modifier.weight(1f))
                            Switch(
                                checked = onlyComplete,
                                onCheckedChange = { onlyComplete = it },
                                colors = SwitchDefaults.colors(checkedThumbColor = Palette.Sheet, checkedTrackColor = Palette.Ink, uncheckedThumbColor = Palette.Ink3, uncheckedTrackColor = Palette.Line, uncheckedBorderColor = Palette.Line),
                            )
                        }
                    }
                }
                Text(
                    if (chosen.isEmpty()) PhotosWords.CHOOSE_A_PHOTO else PhotosWords.kit(chosen.size, if (contactsOn && addList) households else null),
                    style = Look.small,
                )
                if (printCount > 0 && chosen.isNotEmpty()) {
                    Text(PhotosWords.printSize(printCount), style = Look.small)
                }
                failure?.let { Text(it, style = Look.body.copy(color = Palette.Error)) }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PrimarySunButton(
                        text = PhotosWords.SAVE_ZIP,
                        enabled = !busy && chosen.isNotEmpty(),
                        onClick = { saveZip.launch(PhotosWords.kitFolderName(year) + ".zip") },
                        modifier = Modifier.weight(1f),
                    )
                    QuietOutlineButton(
                        text = PhotosWords.SHARE,
                        enabled = !busy && chosen.isNotEmpty(),
                        onClick = ::share,
                        modifier = Modifier.weight(1f),
                    )
                }
                Spacer(Modifier.height(4.dp))
            }
        }
    }
}

/** Where a kit's originals wait while it's made: emptied before and after. */
private fun originalsFolder(context: Context): File = File(context.cacheDir, "card-kit-originals").apply { mkdirs() }

/**
 * The home library's original of [assetId], written into [folder] named for its kind (`<id>.heic`, an unknown kind
 * `.jpg`, as the iPhone names it); null when the hub can't give it now, and then the proof goes in the kit instead.
 */
private suspend fun fetchOriginal(calls: HubPhotosCalls, assetId: String, folder: File): File? {
    val raw = File(folder, HubPhotoFiles.safeName(assetId))
    return try {
        val saved = calls.asset(assetId, HubPhotoSize.Original, raw.absolutePath)
        val ext = PhotosWords.extensionFor(saved.contentType)
        withContext(Dispatchers.IO) {
            if (!raw.isFile || raw.length() == 0L) {
                raw.delete()
                null
            } else {
                val named = File(folder, "${raw.name}.$ext")
                if (raw.renameTo(named)) {
                    named
                } else {
                    raw.delete()
                    null
                }
            }
        }
    } catch (_: CoreRefusal) {
        withContext(Dispatchers.IO) { raw.delete() }
        null
    }
}

/**
 * Writes [kit] where the app's FileProvider shares from (`cacheDir/exports/`), in a folder of its own, and returns
 * its files' content URIs, in order. An older kit's folder there is cleared first.
 */
private fun shareableKit(context: Context, kit: CardKit): List<Uri> {
    val exports = File(context.cacheDir, "exports").apply { mkdirs() }
    exports.listFiles { f -> f.isDirectory && f.name.startsWith("card-kit-share-") }?.forEach { it.deleteRecursively() }
    val base = File(exports, "card-kit-share-${System.nanoTime()}").apply { mkdirs() }
    val folder = kit.writeFolder(base)
    return kit.items.map { FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", File(folder, it.name)) }
}

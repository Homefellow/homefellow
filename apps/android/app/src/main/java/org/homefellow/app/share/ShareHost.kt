package org.homefellow.app.share

import org.homefellow.app.core.BuiltInApp
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.homefellow.app.HomeModel
import org.homefellow.app.HomeState
import org.homefellow.app.contacts.ContactsCalls
import org.homefellow.app.contacts.ContactsImportSheet
import org.homefellow.app.contacts.ContactsWords
import org.homefellow.app.contacts.CsvFile
import org.homefellow.app.ThisDevice
import org.homefellow.app.contacts.contactsDoor
import org.homefellow.app.design.Look
import org.homefellow.app.design.Palette
import org.homefellow.app.family.ListsActions
import org.homefellow.app.photos.CollectionChooserSheet
import org.homefellow.app.photos.NewPhotoPick
import org.homefellow.app.photos.PhotoCollection
import org.homefellow.app.photos.PhotosCalls
import org.homefellow.app.photos.PhotosProof
import org.homefellow.app.photos.PhotosWords
import org.homefellow.app.photos.photosDoor

/**
 * What was shared to Homefellow from another app, once the app is open ([ShareRouting.next]): a CSV file goes to
 * the address book's import preview, photos to **Save to Photos**; a file that can't be brought in says so first;
 * with the app off, a grown-up is asked to turn it on and a child told who can, on a sheet that stays until Done; a
 * family screen or a shared device sets it aside, saying nothing. After an import it says what it did ("Added 12,
 * updated 3") and the address book opens, inside Home, so what came in can be seen.
 */
@Composable
fun ShareHost(model: HomeModel, state: HomeState) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var addingLine by remember { mutableStateOf<String?>(null) }
    var turningOn by remember { mutableStateOf(false) }
    val pending = state.pendingShare ?: return
    val kind = pending.kind
    val app = if (kind == Shared.Images) BuiltInApp.Photos else BuiltInApp.Contacts
    val appOn = app in state.deviceApps.active
    if (app !in state.deviceApps.settings || (!appOn && !state.isChild && !state.canManageHouseholdApps)) {
        LaunchedEffect(pending) { model.consumeShare() }
        return
    }
    val next = ShareRouting.next(
        kind = kind,
        onScreen = state.familyScreen || state.shared,
        child = state.isChild,
        canChange = !state.cannotChange,
        appOn = appOn,
        refused = pending is PendingShare.CsvTooLarge || pending is PendingShare.CsvUnreadable,
    )
    val photosShared = (pending as? PendingShare.Images)?.uris?.size

    when (next) {
        ShareNext.Ignore -> LaunchedEffect(pending) { model.consumeShare() }
        ShareNext.GrownUpCanTurnOn -> ShareSaysSheet(
            title = if (kind == Shared.Images) ShareWords.SAVE_TO_PHOTOS else ShareWords.ADDRESS_BOOK,
            line = ShareWords.grownUpCanTurnOn(ShareWords.app(kind)),
            detail = photosShared?.let(ShareWords::photos),
            onDone = { model.consumeShare() },
        )
        ShareNext.GrownUpsPhoneImports -> ShareSaysSheet(
            title = ShareWords.ADDRESS_BOOK,
            line = ShareWords.grownUpsDeviceImports(ThisDevice.word),
            onDone = { model.consumeShare() },
        )
        ShareNext.AskToTurnOn -> {
            val photos = kind == Shared.Images
            AlertDialog(
                onDismissRequest = { if (!turningOn) model.consumeShare() },
                containerColor = Palette.Sheet,
                title = {
                    Text(
                        if (photos) {
                            ShareWords.turnOnPhotosQuestion((pending as? PendingShare.Images)?.uris?.size ?: 2)
                        } else {
                            ShareWords.TURN_ON_ADDRESS_BOOK_QUESTION
                        },
                        style = Look.lead,
                    )
                },
                confirmButton = {
                    TextButton(
                        enabled = !turningOn,
                        onClick = {
                            turningOn = true
                            scope.launch {
                                // Once it's on, the share goes on to the preview or Save to Photos.
                                if (!model.turnOnHouseholdApp(app)) model.consumeShare()
                                turningOn = false
                            }
                        },
                    ) {
                        Text(
                            if (photos) ShareWords.TURN_ON_PHOTOS else ShareWords.TURN_ON_ADDRESS_BOOK,
                            style = Look.heading.copy(color = Palette.Accent),
                        )
                    }
                },
                dismissButton = {
                    TextButton(enabled = !turningOn, onClick = { model.consumeShare() }) {
                        Text(ShareWords.NOT_NOW, style = Look.heading.copy(color = Palette.Ink2))
                    }
                },
            )
        }
        ShareNext.Go -> when (pending) {
            is PendingShare.CsvTooLarge -> ShareSaysSheet(
                title = ShareWords.ADDRESS_BOOK,
                line = ShareWords.TOO_LARGE,
                error = true,
                onDone = { model.consumeShare() },
            )
            is PendingShare.CsvUnreadable -> ShareSaysSheet(
                title = ShareWords.ADDRESS_BOOK,
                line = ShareWords.UNREADABLE,
                error = true,
                onDone = { model.consumeShare() },
            )
            is PendingShare.Csv -> {
                val calls = remember(model) { ContactsCalls(model.contactsDoor()) }
                ContactsImportSheet(
                    calls = calls,
                    file = CsvFile(name = pending.name, csv = pending.text),
                    year = state.today().year.toString(),
                    onDismiss = { model.consumeShare() },
                    onImported = { result ->
                        // Says what it did ("Added 12, updated 3"), then the address book opens, inside Home, so
                        // what came in can be seen (the guide's section 27, every app).
                        val done = ShareRouting.afterImport(result)
                        model.consumeShare()
                        model.showToast(done.note)
                        if (done.openAddressBook) model.navigation.openContactsScreen()
                    },
                )
            }
            is PendingShare.Images -> {
                fun save(collection: PhotoCollection) {
                    val uris = pending.uris
                    addingLine = PhotosWords.adding(1, uris.size)
                    scope.launch {
                        val made = arrayOfNulls<PhotosProof.Proof>(uris.size)
                        // Saved as one batch, "Adding 3 of 8…", the household read afresh once at the end.
                        val result = PhotosCalls(model.photosDoor()).addEach(
                            collection = collection,
                            count = uris.size,
                            onProgress = { done, of -> addingLine = PhotosWords.adding(done, of) },
                            release = { i -> made[i]?.let { p -> withContext(Dispatchers.IO) { File(p.path).delete() } } },
                        ) { i ->
                            PhotosProof.make(context, uris[i])?.also { made[i] = it }?.let { NewPhotoPick(path = it.path, takenOn = it.takenOn) }
                        }
                        addingLine = null
                        if (result.added == 0 && result.refusal?.code == org.homefellow.app.core.RefusalCode.RecordChanged.wire) {
                            model.showToast(PhotosWords.added(result))
                            return@launch
                        }
                        model.consumeShare()
                        // Undo when exactly one went in, on a child's phone too (the iPhone's Save to Photos).
                        ListsActions.showUndoOrToast(
                            model,
                            isChild = false,
                            message = PhotosWords.added(result),
                            entry = result.undoEntry,
                        )
                    }
                }
                CollectionChooserSheet(
                    model = model,
                    state = state,
                    title = ShareWords.SAVE_TO_PHOTOS,
                    line = ShareWords.photos(pending.uris.size),
                    busyLine = addingLine,
                    offerNew = true,
                    onChoose = ::save,
                    onDismiss = { model.consumeShare() },
                )
            }
        }
    }
}

/**
 * What a share is met with when it can't go on here: a sheet with what it is ("Address book", "Save to Photos"), the
 * one sentence that says why ("A grown-up can turn on Photos in Settings."), and Done, as the iPhone's sheet has it.
 */
@Composable
private fun ShareSaysSheet(title: String, line: String, detail: String? = null, error: Boolean = false, onDone: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDone,
        containerColor = Palette.Sheet,
        title = { Text(title, style = Look.lead) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(line, style = Look.body.copy(color = if (error) Palette.Error else Palette.Ink))
                detail?.let { Text(it, style = Look.body.copy(color = Palette.Ink2)) }
            }
        },
        confirmButton = {
            TextButton(onClick = onDone) { Text(ShareWords.DONE, style = Look.heading.copy(color = Palette.Accent)) }
        },
    )
}

package org.homefellow.app.share

import org.homefellow.app.core.ClientLimits
import android.net.Uri
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.util.Locale

/** What another app shared with Homefellow, by its kind and names alone. */
enum class Shared { Csv, Images, Unsupported }

/** A share kept until the app is open to look at it (read already, so nothing waits on the other app). */
sealed interface PendingShare {
    /** A CSV file's text and name, for the address book's import preview. */
    data class Csv(val text: String, val name: String = "address-book.csv") : PendingShare

    /** A CSV file larger than the core reads (1 MB). */
    data object CsvTooLarge : PendingShare

    /** A CSV file that couldn't be read. */
    data object CsvUnreadable : PendingShare

    /** Photos, by the other app's content addresses (read while this app holds the grant). */
    data class Images(val uris: List<Uri>) : PendingShare

    val kind: Shared get() = if (this is Images) Shared.Images else Shared.Csv
}

/** What to do with a share on this device. */
enum class ShareNext {
    /** Not something Homefellow takes, or a family screen or the household's shared device: set aside, saying nothing. */
    Ignore,

    /** A grown-up's phone with the app off: asks to turn it on. */
    AskToTurnOn,

    /** A child's phone with the app off: "A grown-up can turn on Photos in Settings." */
    GrownUpCanTurnOn,

    /** A child's phone with a CSV file: "A grown-up's phone can import this file." */
    GrownUpsPhoneImports,

    /** On to the import preview, or Save to Photos. */
    Go,
}

/** What follows a shared CSV file's import: the note that says what it did, and whether the address book opens. */
data class ShareImportDone(val note: String, val openAddressBook: Boolean)

/** The pure rules for files and photos shared to Homefellow from another app. */
object ShareRouting {
    /**
     * Whether a share is kept to look at once the app is open: while the household is still opening it waits; on a
     * phone that belongs and is past setup it's kept; anywhere else (not set up, in setup, removed) it's set aside,
     * saying nothing, as the iPhone does, including one that waited while opening and then opened into setup.
     */
    fun keepsShare(s: org.homefellow.app.HomeState): Boolean =
        s.phase == org.homefellow.app.HomeState.Phase.Opening ||
            (s.phase == org.homefellow.app.HomeState.Phase.Member && s.setupStep == org.homefellow.app.HomeState.SetupStep.Done)

    /**
     * After a shared CSV file is imported: "Added 12, updated 3", then the address book opens (inside Home) so what
     * came in can be seen, as on the iPhone and the Mac (docs/app.md, section 27).
     */
    fun afterImport(result: org.homefellow.app.contacts.CsvImported): ShareImportDone =
        ShareImportDone(org.homefellow.app.contacts.ContactsWords.importedNote(result), openAddressBook = true)

    const val ACTION_SEND = "android.intent.action.SEND"
    const val ACTION_SEND_MULTIPLE = "android.intent.action.SEND_MULTIPLE"

    /** The kinds a CSV (or tab-separated) file comes as, taken like a CSV as the iPhone takes them. */
    val CSV_TYPES: Set<String> = setOf("text/csv", "text/comma-separated-values", "application/csv", "text/tab-separated-values")

    /** The most photos one share takes, as the iPhone's share extension does. */
    const val MAX_SHARED_PHOTOS = 30

    /** The most of a CSV file the core reads (docs/ffi.md, `contacts_import_csv`: more is `too_long`). */
    const val MAX_CSV_BYTES = ClientLimits.MAX_CSV_BYTES

    /**
     * What a share is: a CSV file (one of the CSV kinds, or plain text whose name ends in `.csv`), photos (any image
     * kind, one or several), or something else, which is let be quietly. The manifest doesn't offer Homefellow for
     * plain text, so a plain-text share only arrives when another app sends it here by name; it's still taken only
     * as a `.csv` file.
     */
    fun classify(action: String?, mimeType: String?, displayNames: List<String?>): Shared {
        if (action != ACTION_SEND && action != ACTION_SEND_MULTIPLE) return Shared.Unsupported
        val type = mimeType?.substringBefore(';')?.trim()?.lowercase(Locale.ROOT).orEmpty()
        return when {
            type in CSV_TYPES -> Shared.Csv
            type == "text/plain" && displayNames.any { name ->
                name?.trim()?.lowercase(Locale.ROOT)?.let { it.endsWith(".csv") || it.endsWith(".tsv") } == true
            } -> Shared.Csv
            type.startsWith("image/") -> Shared.Images
            else -> Shared.Unsupported
        }
    }

    /**
     * What to do with a share of [kind] here: never on a family screen or a shared device (set aside, saying
     * nothing); on a phone that can't change anything, nothing; a file that can't be brought in ([refused]: too large,
     * unreadable) says so at once, before anything is asked, as the iPhone does; with the app ([appOn]: Address book
     * for a CSV file, Photos for photos) off, a grown-up is asked to turn it on and a child told who can; a child's
     * phone never imports a CSV file.
     */
    fun next(
        kind: Shared,
        onScreen: Boolean,
        child: Boolean,
        canChange: Boolean,
        appOn: Boolean,
        refused: Boolean = false,
    ): ShareNext = when {
        kind == Shared.Unsupported -> ShareNext.Ignore
        onScreen -> ShareNext.Ignore
        !canChange -> ShareNext.Ignore
        refused -> ShareNext.Go
        !appOn && child -> ShareNext.GrownUpCanTurnOn
        !appOn -> ShareNext.AskToTurnOn
        child && kind == Shared.Csv -> ShareNext.GrownUpsPhoneImports
        else -> ShareNext.Go
    }
}

/** Every word a share is met with (docs/app.md, "The words"): warm, plain, sentence case, no exclamation marks. */
object ShareWords {
    const val ADDRESS_BOOK = "Address book"
    const val PHOTOS = "Photos"
    const val TURN_ON_ADDRESS_BOOK_QUESTION = "Turn on Address book to import this file?"
    const val TURN_ON_ADDRESS_BOOK = "Turn on Address book"
    const val TURN_ON_PHOTOS_QUESTION = "Turn on Photos to save these?"
    const val UNREADABLE = "That file couldn't be read. Save it as CSV and try again."
    const val TURN_ON_PHOTOS = "Turn on Photos"
    const val NOT_NOW = "Not now"
    const val DONE = "Done"

    /** "A grown-up's phone can import this file.", with the device's own word ("tablet" on a tablet). */
    fun grownUpsDeviceImports(device: String): String = "A grown-up's $device can import this file."
    const val SAVE_TO_PHOTOS = "Save to Photos"
    const val TOO_LARGE = "This file is too large to import."

    /** "Turn on Photos to save these?", "…to save this?" for one. */
    fun turnOnPhotosQuestion(n: Int): String = if (n == 1) "Turn on Photos to save this?" else TURN_ON_PHOTOS_QUESTION

    /** "A grown-up can turn on Photos in Settings." */
    fun grownUpCanTurnOn(app: String): String = "A grown-up can turn on $app in Settings."

    /** The household app a share of [kind] needs. */
    fun app(kind: Shared): String = if (kind == Shared.Images) PHOTOS else ADDRESS_BOOK

    /** "1 photo", "3 photos". */
    fun photos(n: Int): String = if (n == 1) "1 photo" else "$n photos"
}

/**
 * A CSV file's bytes as text, the same way on every app (apps/ios/Core/ContactsWords.swift, `ContactsFile.text`):
 * UTF-8 first, read strictly (a byte-order mark kept, which the core takes off); then UTF-16 when the file starts with
 * its mark (Excel's "Unicode text"); else Windows Latin (`windows-1252`), how Excel on Windows saves a plain CSV, so
 * "José" and its curly quotes come through. Bytes that are none of those are read as UTF-8, any broken ones replaced.
 */
object CsvText {
    private val WINDOWS_LATIN: Charset = Charset.forName("windows-1252")

    fun decode(bytes: ByteArray): String {
        strictly(bytes, Charsets.UTF_8)?.let { return it }
        val utf16Mark = bytes.size >= 2 &&
            ((bytes[0] == 0xFF.toByte() && bytes[1] == 0xFE.toByte()) || (bytes[0] == 0xFE.toByte() && bytes[1] == 0xFF.toByte()))
        if (utf16Mark) strictly(bytes, Charsets.UTF_16)?.let { return it }
        return strictly(bytes, WINDOWS_LATIN) ?: String(bytes, Charsets.UTF_8)
    }

    /** [bytes] read as [charset], or null at the first byte that isn't one of its characters. */
    private fun strictly(bytes: ByteArray, charset: Charset): String? = try {
        charset.newDecoder()
            .onMalformedInput(CodingErrorAction.REPORT)
            .onUnmappableCharacter(CodingErrorAction.REPORT)
            .decode(ByteBuffer.wrap(bytes))
            .toString()
    } catch (_: CharacterCodingException) {
        null
    }
}

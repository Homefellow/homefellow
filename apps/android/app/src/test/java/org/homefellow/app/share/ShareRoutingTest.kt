package org.homefellow.app.share

import java.nio.charset.Charset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** Files and photos shared to Homefellow from another app: what they are, and what each device does with them. */
class ShareRoutingTest {

    private val send = ShareRouting.ACTION_SEND
    private val sendMany = ShareRouting.ACTION_SEND_MULTIPLE

    @Test
    fun aCsvFileIsACsvFile() {
        assertEquals(Shared.Csv, ShareRouting.classify(send, "text/csv", listOf("riveras-cards.csv")))
        assertEquals(Shared.Csv, ShareRouting.classify(send, "text/comma-separated-values", listOf("cards")))
        assertEquals(Shared.Csv, ShareRouting.classify(send, "application/csv", emptyList()))
        assertEquals("tab-separated, taken like a CSV", Shared.Csv, ShareRouting.classify(send, "text/tab-separated-values", emptyList()))
        assertEquals(Shared.Csv, ShareRouting.classify(send, "text/plain", listOf("cards.tsv")))
        assertEquals(Shared.Csv, ShareRouting.classify(send, "text/csv; charset=utf-8", emptyList()))
        assertEquals("text, sent as text/csv", Shared.Csv, ShareRouting.classify(send, "text/csv", emptyList()))
        assertEquals(Shared.Csv, ShareRouting.classify(sendMany, "text/csv", listOf("a.csv", "b.csv")))
    }

    @Test
    fun plainTextIsACsvFileOnlyByItsName() {
        assertEquals(Shared.Csv, ShareRouting.classify(send, "text/plain", listOf("Holiday cards 2026.CSV")))
        assertEquals(Shared.Unsupported, ShareRouting.classify(send, "text/plain", listOf("notes.txt")))
        assertEquals("a link or some words", Shared.Unsupported, ShareRouting.classify(send, "text/plain", emptyList()))
        assertEquals(Shared.Unsupported, ShareRouting.classify(send, "text/plain", listOf(null)))
    }

    @Test
    fun theShareSheetOffersHomefellowForCsvFilesAndPhotosOnly() {
        val manifest = listOf(
            File("src/main/AndroidManifest.xml"),
            File("app/src/main/AndroidManifest.xml"),
            File("apps/android/app/src/main/AndroidManifest.xml"),
        ).firstOrNull { it.isFile } ?: error("Could not locate AndroidManifest.xml from ${File(".").absolutePath}")
        val doc = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }.newDocumentBuilder().parse(manifest)
        val android = "http://schemas.android.com/apk/res/android"
        val filters = doc.getElementsByTagName("intent-filter")
        val typesBySendAction = mutableMapOf<String, Set<String>>()
        for (i in 0 until filters.length) {
            val filter = filters.item(i) as Element
            val actions = filter.getElementsByTagName("action").let { a ->
                (0 until a.length).map { (a.item(it) as Element).getAttributeNS(android, "name") }
            }
            val types = filter.getElementsByTagName("data").let { d ->
                (0 until d.length).map { (d.item(it) as Element).getAttributeNS(android, "mimeType") }
            }.filter { it.isNotEmpty() }.toSet()
            actions.filter { it == send || it == sendMany }.forEach { typesBySendAction[it] = types }
        }
        val wanted = ShareRouting.CSV_TYPES + "image/*"
        assertEquals("a single share", wanted, typesBySendAction[send])
        assertEquals("several at once", wanted, typesBySendAction[sendMany])
        typesBySendAction.values.forEach { types ->
            assertFalse("not in every share sheet for links and words", types.any { it.startsWith("text/plain") || it == "*/*" || it == "text/*" })
        }
    }

    @Test
    fun photosArePhotosOneOrSeveral() {
        assertEquals(Shared.Images, ShareRouting.classify(send, "image/jpeg", listOf("IMG_0042.jpg")))
        assertEquals(Shared.Images, ShareRouting.classify(sendMany, "image/*", listOf("a.jpg", "b.heic", "c.png")))
        assertEquals(Shared.Images, ShareRouting.classify(sendMany, "image/png", emptyList()))
    }

    @Test
    fun anythingElseIsLetBe() {
        assertEquals(Shared.Unsupported, ShareRouting.classify(send, "video/mp4", listOf("lake.mp4")))
        assertEquals(Shared.Unsupported, ShareRouting.classify(send, "*/*", listOf("x.csv.zip")))
        assertEquals(Shared.Unsupported, ShareRouting.classify(send, null, emptyList()))
        assertEquals("not a share", Shared.Unsupported, ShareRouting.classify("android.intent.action.VIEW", "text/csv", listOf("a.csv")))
    }

    @Test
    fun whatEachDeviceDoesWithAShare() {
        fun next(kind: Shared, onScreen: Boolean = false, child: Boolean = false, canChange: Boolean = true, appOn: Boolean = true) =
            ShareRouting.next(kind, onScreen, child, canChange, appOn)

        assertEquals(ShareNext.Go, next(Shared.Csv))
        assertEquals(ShareNext.Go, next(Shared.Images))
        assertEquals("a child picks photos", ShareNext.Go, next(Shared.Images, child = true))
        assertEquals(ShareNext.GrownUpsPhoneImports, next(Shared.Csv, child = true))
        assertEquals(ShareNext.AskToTurnOn, next(Shared.Csv, appOn = false))
        assertEquals(ShareNext.AskToTurnOn, next(Shared.Images, appOn = false))
        assertEquals(ShareNext.GrownUpCanTurnOn, next(Shared.Images, child = true, appOn = false))
        assertEquals(ShareNext.GrownUpCanTurnOn, next(Shared.Csv, child = true, appOn = false))
        assertEquals("a family screen sets it aside, saying nothing", ShareNext.Ignore, next(Shared.Csv, onScreen = true))
        assertEquals(ShareNext.Ignore, next(Shared.Images, onScreen = true, appOn = false))
        // A file too large says so before anything is asked, as the iPhone does.
        assertEquals(ShareNext.Go, ShareRouting.next(Shared.Csv, false, false, true, appOn = false, refused = true))
        assertEquals(ShareNext.Go, ShareRouting.next(Shared.Csv, false, true, true, appOn = false, refused = true))
        assertEquals(ShareNext.Ignore, ShareRouting.next(Shared.Csv, true, false, true, appOn = false, refused = true))
        assertEquals(ShareNext.Ignore, next(Shared.Images, canChange = false))
        assertEquals(ShareNext.Ignore, next(Shared.Unsupported))
    }

    @Test
    fun theWords() {
        assertEquals("A grown-up can turn on Photos in Settings.", ShareWords.grownUpCanTurnOn(ShareWords.app(Shared.Images)))
        assertEquals("A grown-up can turn on Address book in Settings.", ShareWords.grownUpCanTurnOn(ShareWords.app(Shared.Csv)))
        assertEquals("Turn on Photos to save this?", ShareWords.turnOnPhotosQuestion(1))
        assertEquals("Turn on Photos to save these?", ShareWords.turnOnPhotosQuestion(3))
        assertEquals("1 photo", ShareWords.photos(1))
        assertEquals("3 photos", ShareWords.photos(3))
        assertEquals("the device's own word", "A grown-up's tablet can import this file.", ShareWords.grownUpsDeviceImports("tablet"))
        assertEquals("A grown-up's phone can import this file.", ShareWords.grownUpsDeviceImports("phone"))
        assertEquals("the share extension's most", 30, ShareRouting.MAX_SHARED_PHOTOS)
        val all = listOf(
            ShareWords.TURN_ON_ADDRESS_BOOK_QUESTION, ShareWords.TURN_ON_ADDRESS_BOOK, ShareWords.TURN_ON_PHOTOS_QUESTION,
            ShareWords.TURN_ON_PHOTOS, ShareWords.NOT_NOW, ShareWords.grownUpsDeviceImports("tablet"),
            ShareWords.SAVE_TO_PHOTOS, ShareWords.TOO_LARGE, ShareWords.UNREADABLE,
        )
        all.forEach { words -> assertFalse("no exclamation marks: $words", words.contains('!')) }
    }

    // ---- A CSV file's text, however it was saved (the same as the iPhone's) ----

    private val riveras = "Name,Address Line 1,City\r\nJosé Rivera,“12 Oak St”,Springfield\r\nZoë Müller,3 Elm Ave,Shelbyville\r\n"

    @Test
    fun aUtf8CsvReadsAsItIs() {
        assertEquals(riveras, CsvText.decode(riveras.toByteArray(Charsets.UTF_8)))
        assertEquals("", CsvText.decode(ByteArray(0)))
    }

    @Test
    fun aUtf8CsvWithItsMarkKeepsTheMarkForTheCore() {
        val bom = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte())
        // The core takes the mark off (`contacts_csv`), as it does for the iPhone's.
        assertEquals("\uFEFF" + riveras, CsvText.decode(bom + riveras.toByteArray(Charsets.UTF_8)))
    }

    @Test
    fun excelsUnicodeTextReadsAsUtf16ByItsMark() {
        val little = byteArrayOf(0xFF.toByte(), 0xFE.toByte()) + riveras.toByteArray(Charsets.UTF_16LE)
        assertEquals(riveras, CsvText.decode(little))
        val big = byteArrayOf(0xFE.toByte(), 0xFF.toByte()) + riveras.toByteArray(Charsets.UTF_16BE)
        assertEquals(riveras, CsvText.decode(big))
    }

    @Test
    fun aCsvExcelSavedOnWindowsReadsAsWindowsLatin() {
        val latin = riveras.toByteArray(Charset.forName("windows-1252"))
        assertEquals("José keeps his accent and the quotes stay curly", riveras, CsvText.decode(latin))
        assertTrue(CsvText.decode(latin).contains("José Rivera"))
        assertTrue(CsvText.decode(latin).contains("“12 Oak St”"))
        // Read as UTF-8 regardless, José would have been broken.
        assertFalse(String(latin, Charsets.UTF_8).contains("José"))
    }

    @Test
    fun bytesThatAreNoneOfThoseAreStillRead() {
        // 0x81 isn't a Windows Latin character: read as UTF-8, the broken byte replaced, never thrown.
        val odd = "Name\r\nRivera".toByteArray(Charsets.US_ASCII) + byteArrayOf(0x81.toByte())
        assertTrue(CsvText.decode(odd).startsWith("Name\r\nRivera"))
    }

    @Test
    fun aSharedImportSaysWhatItDidThenOpensTheAddressBook() {
        val done = ShareRouting.afterImport(org.homefellow.app.contacts.CsvImported(emptyList(), 12, 3, 40, 0, 0, 0, false))
        assertEquals("Added 12, updated 3", done.note)
        assertTrue("the address book opens so what came in can be seen", done.openAddressBook)
    }

    @Test
    fun aShareIsKeptOnlyWhileOpeningOrPastSetup() {
        val opening = org.homefellow.app.HomeState(phase = org.homefellow.app.HomeState.Phase.Opening)
        assertTrue("waits while the household opens", ShareRouting.keepsShare(opening))
        val member = opening.copy(phase = org.homefellow.app.HomeState.Phase.Member, setupStep = org.homefellow.app.HomeState.SetupStep.Done)
        assertTrue(ShareRouting.keepsShare(member))
        assertFalse("opened into setup: set aside", ShareRouting.keepsShare(member.copy(setupStep = org.homefellow.app.HomeState.SetupStep.Meet)))
        assertFalse(ShareRouting.keepsShare(opening.copy(phase = org.homefellow.app.HomeState.Phase.NotSetUp)))
    }
}

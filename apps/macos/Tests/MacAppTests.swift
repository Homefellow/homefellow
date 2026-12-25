import CoreGraphics
import XCTest
@testable import Homefellow

final class MacAppTests: XCTestCase {
    @MainActor
    func testDisablingAppsClosesOldSelectionsAndPreventsStaleSidebarCommands() {
        let router = MacRouter()
        router.selectedChatID = "chat"
        router.selectedContactID = "jo"
        router.selectedPhotoCollectionID = "cards"
        router.choose(.list("groceries"))
        router.addingList = true
        router.ensureValidSection([.photos])
        router.choose(.list("groceries"))
        router.choose(.place(.contacts))
        XCTAssertEqual(router.section, .apps)
        XCTAssertNil(router.lastApp)
        XCTAssertNil(router.selectedContactID)
        XCTAssertNil(router.selectedListID)
        XCTAssertFalse(router.addingList)
        XCTAssertEqual(router.selectedPhotoCollectionID, "cards")
        XCTAssertEqual(router.selectedChatID, "chat")
        router.ensureValidSection([.lists])
        XCTAssertNil(router.selectedPhotoCollectionID)
        router.choose(.list("groceries"))
        XCTAssertEqual(router.section, .lists)
        XCTAssertEqual(router.selectedListID, "groceries")
    }

    @MainActor
    func testAppsResumesAListAndNeverRestoresADisabledApp() {
        let r = MacRouter()
        let enabled = MacSection.visibleSections([.lists])
        XCTAssertEqual(enabled.prefix(5).map(\.title), ["Today", "Planner", "Ask", "Household", "Apps"])
        r.choose(.list("groceries"))
        r.section = .calendar
        r.selectApps(available: enabled)
        XCTAssertEqual(r.section, .lists)
        XCTAssertEqual(r.selectedListID, "groceries")
        r.selectApps(available: enabled)
        XCTAssertEqual(r.section, .apps)
        r.section = .lists
        r.reconcileApps(MacSection.visibleSections([]))
        XCTAssertEqual(r.section, .apps)
        XCTAssertNil(r.lastApp)
    }

    func testLibrarySearchIncludesContactsAndHolidayCards() {
        let contacts = ShellItem(id: MacSection.contacts, name: "Address book", symbol: "person", app: .contacts)
        XCTAssertTrue(contacts.matches("CONTACTS"))
        XCTAssertTrue(contacts.matches("holiday cards"))
        XCTAssertFalse(contacts.matches("groceries"))
    }

    func testWeekStartRespectsSundayAndMonday() throws {
        // 2026-11-26 is a Thursday
        let thursday = try XCTUnwrap(Day(year: 2026, month: 11, day: 26))
        XCTAssertEqual(MacCalendarMath.weekStart(for: thursday, weekStarts: "sunday"), Day(year: 2026, month: 11, day: 22))
        XCTAssertEqual(MacCalendarMath.weekStart(for: thursday, weekStarts: "monday"), Day(year: 2026, month: 11, day: 23))
        XCTAssertEqual(MacCalendarMath.weekStart(for: thursday, weekStarts: nil), Day(year: 2026, month: 11, day: 23))
    }

    func testMonthGridCoversWholeMonthAndAlignsToWeekStart() {
        let gridSun = MacCalendarMath.monthGrid(year: 2026, month: 11, weekStarts: "sunday")
        XCTAssertEqual(gridSun.count % 7, 0)
        XCTAssertEqual(gridSun.first, Day(year: 2026, month: 11, day: 1)) // Nov 1 2026 is Sunday
        XCTAssertTrue(gridSun.contains(Day(year: 2026, month: 11, day: 30)!))

        let gridMon = MacCalendarMath.monthGrid(year: 2026, month: 11, weekStarts: "monday")
        XCTAssertEqual(gridMon.count % 7, 0)
        XCTAssertEqual(gridMon.first, Day(year: 2026, month: 10, day: 26)) // Preceding Monday
        XCTAssertEqual(gridMon.last, Day(year: 2026, month: 12, day: 6))
    }

    func testSidebarSectionsRespectHouseholdAppsToggles() {
        XCTAssertEqual(
            MacSection.visibleSections([]),
            [.today, .calendar, .ask, .home, .apps]
        )
        XCTAssertEqual(
            MacSection.visibleSections([.lists]),
            [.today, .calendar, .ask, .home, .apps, .lists]
        )
        XCTAssertEqual(
            MacSection.visibleSections([.chores]),
            [.today, .calendar, .ask, .home, .apps, .chores]
        )
        XCTAssertEqual(
            MacSection.visibleSections([.lists, .chores]),
            [.today, .calendar, .ask, .home, .apps, .lists, .chores]
        )
    }

    @MainActor
    func testAddressBookShowsOnlyWhenOffered() {
        XCTAssertEqual(
            MacSection.visibleSections([.lists, .contacts]),
            [.today, .calendar, .ask, .home, .apps, .lists, .contacts]
        )
        XCTAssertTrue(MacSection.contacts.isHouseholdApp)
        let router = MacRouter()
        router.section = .contacts
        router.ensureValidSection([.lists, .chores, .contacts])
        XCTAssertEqual(router.section, .contacts)
        router.ensureValidSection([.lists, .chores])
        XCTAssertEqual(router.section, .apps)
        XCTAssertNil(router.lastApp)
    }

    @MainActor
    func testPhotosShowsOnlyWhenTurnedOn() {
        XCTAssertEqual(
            MacSection.visibleSections([.contacts, .photos]),
            [.today, .calendar, .ask, .home, .apps, .contacts, .photos]
        )
        XCTAssertEqual(
            MacSection.visibleSections([]),
            [.today, .calendar, .ask, .home, .apps]
        )
        XCTAssertTrue(MacSection.photos.isHouseholdApp)
        XCTAssertEqual(MacSection.photos.title, "Photos")
        let router = MacRouter()
        router.section = .photos
        router.ensureValidSection([.photos])
        XCTAssertEqual(router.section, .photos)
        router.ensureValidSection([.lists, .chores, .contacts])
        XCTAssertEqual(router.section, .apps)
        XCTAssertNil(router.lastApp)
    }

    func testPhotosWordsAndCardKitNames() throws {
        let c = try CoreJSON.decoder.decode(PhotoCollection.self, from: Data("""
        {"id": "0123456789abcdef0123456789abcd01", "title": "2026 holiday cards", "kind": "holiday_card", "year": "2026", "note": null,
         "external_source": null, "pick_count": 12, "vote_count": 9, "cover": null}
        """.utf8))
        XCTAssertEqual(PhotosWords.count(c), "12 of 60")
        XCTAssertEqual(PhotosWords.kind(of: c), "Holiday cards")
        XCTAssertEqual(PhotosWords.line(c), "2026 · 12 photos · 9 likes")
        XCTAssertEqual(PhotosWords.recipientsFileName(.minted, year: "2026"), "recipients-minted-2026.csv")
        XCTAssertEqual(PhotosWords.photoFileName(index: 2, caption: "First snow"), "03-first-snow.jpg")
        XCTAssertEqual(PhotosWords.kitFolderName(year: c.year), "card-kit-2026")
    }

    func testAProofMadeOnAMacFitsTheCore() throws {
        let space = try XCTUnwrap(CGColorSpace(name: CGColorSpace.sRGB))
        let cx = try XCTUnwrap(CGContext(data: nil, width: 2600, height: 1800, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                         bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue))
        cx.setFillColor(CGColor(srgbRed: 0.8, green: 0.86, blue: 0.94, alpha: 1))
        cx.fill(CGRect(x: 0, y: 0, width: 2600, height: 1800))
        let proof = try PhotosProof.make(image: try XCTUnwrap(cx.makeImage()))
        defer { try? FileManager.default.removeItem(at: proof.url) }
        XCTAssertEqual(proof.width, PhotosProof.maxLongSide)
        XCTAssertLessThanOrEqual(proof.bytes, PhotosProof.maxBytes)
    }

    func testAddressBookWords() throws {
        let c = try CoreJSON.decoder.decode(Contact.self, from: Data("""
        {"id": "0123456789abcdef0123456789abcdef", "label": "The Miller Family", "greeting": "Alex & Priya", "street1": "12 Oak St",
         "city": "Springfield", "region": "IL", "postal_code": "62704", "tags": ["holiday_cards"], "missing_address": [], "card_years": []}
        """.utf8))
        XCTAssertEqual(ContactsWords.addressCheck(c),
                       "Hi Alex & Priya, we're getting our holiday cards ready. Is this still the best address for you? 12 Oak St, Springfield, IL 62704")
        XCTAssertEqual(ContactsWords.format(.avery), "Avery labels (5160)")
    }

    func testChoreDaysLabels() {
        XCTAssertEqual(MacCalendarMath.choreDaysLabel(127), "Every day")
        XCTAssertEqual(MacCalendarMath.choreDaysLabel(31), "Weekdays")
        XCTAssertEqual(MacCalendarMath.choreDaysLabel(96), "Weekends")
        XCTAssertEqual(MacCalendarMath.choreDaysLabel(1 | 4), "Mon, Wed")
    }

    func testPlatformWordsPossessiveAndDigits() {
        XCTAssertEqual(PlatformWords.possessive("Sam"), "Sam's")
        XCTAssertEqual(PlatformWords.possessive("The Riveras"), "The Riveras'")
        XCTAssertEqual(PlatformWords.digits("481205"), "481 205")
    }

    @MainActor
    func testRouterReturnsToLibraryWhenDisabledAppWasSelected() {
        let router = MacRouter()
        router.section = .chores
        router.ensureValidSection([.lists])
        XCTAssertEqual(router.section, .apps)
        XCTAssertNil(router.lastApp)

        router.section = .lists
        router.ensureValidSection([.chores])
        XCTAssertEqual(router.section, .apps)
        XCTAssertNil(router.lastApp)
    }

    func testAskReadyNextDecidesDownloadAndUseOnMac() {
        let model = SmallModel.lookups
        XCTAssertEqual(
            AskReady.next(
                hasHousehold: true,
                keep: true,
                chosen: nil,
                fits: true,
                file: model.file,
                state: .notStarted,
                network: .wifi,
                free: model.bytes + ModelDownloader.spareBytes + 1_000_000,
                needed: model.bytes + ModelDownloader.spareBytes
            ),
            .download
        )
        XCTAssertEqual(
            AskReady.next(
                hasHousehold: true,
                keep: true,
                chosen: nil,
                fits: true,
                file: model.file,
                state: .ready,
                network: .wifi,
                free: nil,
                needed: model.bytes + ModelDownloader.spareBytes
            ),
            .use
        )
    }

    func testMacRamTierRecommendationsAndHuggingFaceUrls() throws {
        let gb: UInt64 = 1_073_741_824

        // 8 GB Mac -> Homefellow Ask 4B (3.1 GB Q5_K_M, auto-kept <= 4 GB)
        let rec8 = try XCTUnwrap(SmallModel.forPhone(memory: 8 * gb))
        XCTAssertEqual(rec8.catalogId, "homefellow-ask-4b")
        XCTAssertEqual(rec8.sourceLabel, "Homefellow R2")
        XCTAssertTrue(AskReady.defaultKeep(for: rec8.bytes))

        // 16 GB, 24 GB, and 32 GB+ Macs -> Homefellow Ask 9B (5.7 GB Q4_K_M, opt-in > 4 GB)
        let rec16 = try XCTUnwrap(SmallModel.forPhone(memory: 16 * gb))
        XCTAssertEqual(rec16.catalogId, "homefellow-ask-9b")
        XCTAssertEqual(rec16.sourceLabel, "Homefellow R2")
        XCTAssertFalse(AskReady.defaultKeep(for: rec16.bytes))
        XCTAssertEqual(SmallModel.forPhone(memory: 24 * gb)?.catalogId, "homefellow-ask-9b")
        XCTAssertEqual(SmallModel.forPhone(memory: 32 * gb)?.catalogId, "homefellow-ask-9b")

        // Optional 27B model on 32 GB+ Macs stays hosted directly on Hugging Face
        let opt27 = try XCTUnwrap(SmallModel.platformModels.first { $0.catalogId == "qwen3.5-27b" })
        XCTAssertEqual(opt27.sourceLabel, "Hugging Face")
        XCTAssertFalse(AskReady.defaultKeep(for: opt27.bytes))
        let url27 = try XCTUnwrap(ModelDownloader.downloadURL(for: opt27))
        XCTAssertEqual(url27.scheme, "https")
        XCTAssertEqual(url27.host, "huggingface.co")
        XCTAssertEqual(url27.lastPathComponent, opt27.file)
        XCTAssertTrue(ModelDownloader.isAvailable(for: opt27))

        // Fitting list on 32 GB Mac puts recommended 9B first, followed by optional 27B, 4B, 2B, 0.8B
        let fit32 = SmallModel.fitting(memory: 32 * gb).map(\.catalogId)
        XCTAssertEqual(fit32, ["homefellow-ask-9b", "qwen3.5-27b", "homefellow-ask-4b", "homefellow-ask-2b", "homefellow-ask-0.8b"])
    }

    func testBundledVehicleBrandCatalogsAndOfflineVinDecoding() throws {
        let vehicles = VehicleLists.bundled
        XCTAssertGreaterThanOrEqual(vehicles.version, 2)
        XCTAssertTrue(vehicles.allMakes.contains("Toyota"))
        XCTAssertTrue(vehicles.models("car", make: "Toyota").contains { $0.name == "RAV4" })

        let brands = BrandLists.bundled
        XCTAssertGreaterThanOrEqual(brands.version, 1)
        XCTAssertTrue(brands.brands("furnace").contains("Carrier"))
        XCTAssertTrue(brands.brands("dishwasher").contains("Bosch"))

        let vin = try XCTUnwrap(VIN.normalized("5fn yf6h5 9kb047312"))
        XCTAssertEqual(vin, "5FNYF6H59KB047312")
        XCTAssertTrue(VIN.checks(vin))
        XCTAssertEqual(VIN.make(vin, lists: vehicles), "Honda")
        XCTAssertEqual(VIN.year(vin, thisYear: 2026), 2019)
        XCTAssertFalse(VIN.checks("5FNYF6H50KB047312"))
        XCTAssertNil(VIN.normalized("INVALID-SHORT"))
    }
}

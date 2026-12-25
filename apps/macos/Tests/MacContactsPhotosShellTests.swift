import XCTest
@testable import Homefellow

/// The address book, Photos and the shell around them on a Mac, as the iPhone's words and rules have them: the
/// address book's empty search, sheet titles, its page's own card switches and what an import would change; the card
/// kit's lines; the count beside a collection's order; the note at the foot and how long it stays; the place clicked
/// again; photos handed over from Finder or the Dock; and catching up when the app comes back to the front.
@MainActor
final class MacContactsPhotosShellTests: XCTestCase {

    // MARK: Address book

    func testTheAddressBookSaysTheIPhonesWords() {
        XCTAssertEqual(ContactsWords.emptyList(anyAtAll: true), "No households match")
        XCTAssertEqual(ContactsWords.emptyList(anyAtAll: false), "No households yet")
        XCTAssertEqual(ContactsWords.addressChecked(Day(year: 2026, month: 3, day: 3)!), "Address checked March 3, 2026")
        XCTAssertEqual(ContactsWords.editorTitle(adding: true), "New household")
        XCTAssertEqual(ContactsWords.editorTitle(adding: false), "Edit")
        XCTAssertEqual(ContactsWords.thisYearsCard("2026"), "This year's card, 2026")
        XCTAssertEqual(MacContactsPane.removed, "This household was removed.")
    }

    func testATagKeepsItsAccentsAsTheCoreDoes() {
        // The shared Swift rule the Mac uses (Phase 0): accents kept, nothing cut short.
        XCTAssertEqual(ContactsWords.canonicalTag("Café Friends"), "café_friends")
        XCTAssertEqual(ContactsWords.canonicalTag("Holiday Cards"), "holiday_cards")
        XCTAssertEqual(ContactsWords.canonicalTag(String(repeating: "a", count: 70))?.count, 70)
    }

    func testAnImportsUpdateSaysWhatItChanges() {
        XCTAssertEqual(ContactsWords.changes(["street1", "tags"]), "Changes street and tags")
        XCTAssertEqual(ContactsWords.changes(["city", "postal_code", "card_year"]), "Changes city, zip or postal code and card list")
        XCTAssertEqual(ContactsWords.changes(["restored"]), "Changes brought back")
        XCTAssertNil(ContactsWords.changes([]))
    }

    func testTheHouseholdsOwnCardSwitchesFollowTheListsRules() {
        let today = Day(year: 2026, month: 12, day: 4)!
        // Sent is today and puts them on the list too.
        let sent = CardYearChange.toggle(.sent, on: true, card: nil, today: today)
        XCTAssertEqual(sent.sentOn, .set(today))
        XCTAssertEqual(sent.include, .set(true))
        // Turned off, Sent forgets its day and leaves the list alone.
        let unsent = CardYearChange.toggle(.sent, on: false, card: nil, today: today)
        XCTAssertEqual(unsent.sentOn, .clear)
        XCTAssertEqual(unsent.include, .keep)
        XCTAssertEqual(CardYearChange.toggle(.received, on: true, card: nil, today: today).receivedOn, .set(today))
        XCTAssertEqual(CardYearChange.toggle(.onList, on: false, card: nil, today: today).include, .set(false))
    }

    func testAPhoneOrEmailIsALinkOnlyWhenItMakesOne() {
        XCTAssertEqual(ContactsWords.phoneLink("(555) 010-2233")?.absoluteString, "tel:5550102233")
        XCTAssertNil(ContactsWords.phoneLink("ask Alex"))
        XCTAssertEqual(ContactsWords.emailLink(" priya@example.com ")?.absoluteString, "mailto:priya@example.com")
        XCTAssertNil(ContactsWords.emailLink("not an email"))
    }

    // MARK: Photos

    func testTheCardKitSaysWhatsInItAndWhatCameAtPrintSize() {
        XCTAssertEqual(MacCardKitWords.line(photos: 0, households: 18), "Choose a photo or two.")
        XCTAssertEqual(MacCardKitWords.line(photos: 4, households: 18), "4 photos · 18 households")
        XCTAssertEqual(MacCardKitWords.line(photos: 1, households: nil), "1 photo")
        XCTAssertEqual(MacCardKitWords.cardListHeading("2026"), "The 2026 card list")
        XCTAssertEqual(MacCardKitWords.saved(photos: 4, households: 18, atPrintSize: 0), "Saved 4 photos and 18 households")
        XCTAssertEqual(MacCardKitWords.saved(photos: 4, households: nil, atPrintSize: 2),
                       "Saved 4 photos. 2 at print size from the home library.")
    }

    func testTheCountBesideTheOrderShowsOnlyWhileShowNarrowsIt() {
        XCTAssertNil(MacPhotosCount.line(shown: 12, of: 12, looking: nil))
        XCTAssertEqual(MacPhotosCount.line(shown: 4, of: 12, looking: nil), "4 of 12 photos")
        XCTAssertEqual(MacPhotosCount.line(shown: 12, of: 12, looking: "Looking through 18 of 64 photos…"), "Looking through 18 of 64 photos…")
    }

    func testPhotosOpenedTogetherGoToOneSaveToPhotos() {
        let a = URL(fileURLWithPath: "/tmp/lake-1.jpg"), b = URL(fileURLWithPath: "/tmp/lake-2.heic")
        XCTAssertEqual(IncomingShare.kind(of: a), .image)
        XCTAssertEqual(IncomingShare.kind(of: b), .image)
        let first = MacSharedPhotos.adding(a, to: nil)
        let both = MacSharedPhotos.adding(b, to: first)
        XCTAssertEqual(both.id, first.id, "the sheet already up takes the next photo")
        XCTAssertEqual(both.urls, [a, b])
        XCTAssertEqual(MacSharedPhotos.adding(a, to: both).urls, [a, b], "the same photo isn't added twice")
        XCTAssertEqual(ShareWords.askPhotos(1), "Turn on Photos to save this?")
        XCTAssertEqual(ShareWords.photos(3), "3 photos")
    }

    // MARK: The shell

    func testTheNoteAtTheFootStaysEightSecondsOrTwentyWithVoiceOver() {
        XCTAssertEqual(MacToastTiming.seconds, 8)
        XCTAssertEqual(MacToastTiming.lasts(MacToastTiming.seconds, voiceOver: false), 8)
        XCTAssertEqual(MacToastTiming.lasts(MacToastTiming.seconds, voiceOver: true), 20)
    }

    func testThePlacesHaveTheIPhonesSymbols() {
        XCTAssertEqual(MacSection.today.symbol, "sun.max")
        XCTAssertEqual(MacSection.home.symbol, "house")
        XCTAssertEqual(MacSection.ask.symbol, "text.bubble")
    }

    func testThePlaceClickedAgainGoesBackToItsStart() {
        let router = MacRouter()
        router.todayAllTodos = true
        router.returnToStart(.today)
        XCTAssertFalse(router.todayAllTodos)
        router.openDay(Day(year: 2026, month: 11, day: 26)!)
        router.returnToStart(.calendar)
        XCTAssertNil(router.calendarDay)
        XCTAssertEqual(router.calendarMode, .week)
        // Home's and Lists' chosen page goes (each place then opens on its first), and every place goes to its top.
        router.selectedEntityID = "b1"
        router.selectedListID = "l2"
        for place in MacSection.allCases { router.returnToStart(place) }
        XCTAssertNil(router.selectedEntityID)
        XCTAssertNil(router.selectedListID)
        for place in MacSection.allCases { XCTAssertEqual(router.toTop[place], place == .today || place == .calendar ? 2 : 1, place.rawValue) }
    }

    func testHomesTopIsTheFirstGroupThatShows() {
        XCTAssertEqual(MacHomeTop.id(lists: .empty, canChange: true), "home.group.Getting around")
    }

    func testCatchingUpWhenTheMacComesBackToTheFront() {
        MacFront.reset()
        let opened = Date(timeIntervalSince1970: 1_800_000_000)
        XCTAssertFalse(MacFront.cameBack(at: opened), "not before the window opens")
        MacFront.started(at: opened)
        XCTAssertFalse(MacFront.cameBack(at: opened.addingTimeInterval(1)), "the launch's own activation is the first round")
        XCTAssertTrue(MacFront.cameBack(at: opened.addingTimeInterval(60)))
        MacFront.reset()
    }

    func testARemovedMacSaysSoAboveWhatsHere() {
        XCTAssertEqual(MacRemovedWords.lookingThrough, "This Mac was removed.")
    }
}

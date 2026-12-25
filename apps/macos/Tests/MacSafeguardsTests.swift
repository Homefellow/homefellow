import Foundation
import XCTest
@testable import Homefellow

// What keeps the Mac from doing harm (App/MacSafeguards.swift; PHASE0 Package C): the unlock before any recovery
// words, the questions asked first in the iPhone's words, a child's Mac, and saves that send only what changed.

private let chicago = TimeZone(identifier: "America/Chicago")!
private func day(_ s: String) -> Day { Day(s)! }

private func item(_ starts: String, _ ends: String, allDay: Bool = false, title: String = "Swim practice", place: String? = nil,
                  repeats: RepeatRule? = nil) -> AgendaItem {
    func moment(_ s: String) -> Moment {
        if let w = WallTime(s) { return Moment(w.date(in: chicago)) }
        return Moment(Day(s)!.start(in: chicago))
    }
    return AgendaItem(event: "ev1", occurrence: repeats == nil ? nil : starts, startsAt: moment(starts), endsAt: moment(ends), starts: starts,
                      ends: ends, allDay: allDay, title: title, place: place, calendar: nil, forWhom: [], note: nil, kind: nil, status: nil,
                      gone: false, madeBy: nil, repeats: repeats != nil, moved: false, zoneNotKnown: nil, repeatRule: repeats)
}

private func rule(_ frequency: String, interval: Int = 1, weekdays: [String] = [], until: Day? = nil, count: Int? = nil) -> RepeatRule {
    RepeatRule(frequency: frequency, interval: interval, weekdays: weekdays, position: nil, daysOfMonth: [], months: [], until: until,
               count: count, complicated: false)
}

private func device(_ id: String, person: RowID?, adult: Bool, thisDevice: Bool = false, removed: Bool = false) -> DeviceInfo {
    DeviceInfo(device: id, thisDevice: thisDevice, name: "Device \(id)", person: person, adult: adult, joinedAt: nil,
               removedAt: removed ? 1 : nil, lastEntryAt: nil)
}

private func settings(restsAfter: Int = 5, nightFrom: Int = 21 * 60 + 30, nightTo: Int = 6 * 60 + 30) -> DeviceSettings {
    DeviceSettings(device: "d1", shared: false, name: "Nora's iPad", familyScreen: true, chores: true, lists: true, todos: true,
                   restsAfter: restsAfter, nightFrom: nightFrom, nightTo: nightTo, codeSet: false, calendars: [])
}

final class MacSafeguardsTests: XCTestCase {

    // MARK: Recovery words: Touch ID or the password first

    @MainActor
    func testRecoveryWordsAreNeverReadWithoutTheUnlock() async {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        var read = false
        let shown = await MacRecovery.show(store: store, unlock: { false }, words: { read = true; return "alpha bravo" })
        XCTAssertEqual(shown, .locked)
        XCTAssertFalse(read, "the words aren't read until the person has unlocked")

        let open = await MacRecovery.show(store: store, unlock: { true }, words: { "alpha bravo" })
        XCTAssertEqual(open, .words("alpha bravo"))
        let none = await MacRecovery.show(store: store, unlock: { true }, words: { nil })
        XCTAssertEqual(none, .none)
    }

    @MainActor
    func testNewRecoveryWordsAreNeverMadeWithoutTheUnlock() async {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        var made = false
        let shown = await MacRecovery.make(store: store, unlock: { false }, make: { made = true; return "new words" })
        XCTAssertEqual(shown, .locked)
        XCTAssertFalse(made, "the old words keep working when the unlock isn't given")
        let ok = await MacRecovery.make(store: store, unlock: { true }, make: { "new words" })
        XCTAssertEqual(ok, .words("new words"))
    }

    @MainActor
    func testAnUnlockCannotOutliveAPersonChangeEvenIfTheyReturn() async {
        let runner = PreviewRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let original = store.status?.person
        func unlock() async -> Bool {
            do {
                for person in ["5a1e0000000000000000000000000002", original] {
                    _ = try await Core(runner: runner).setDevicePerson(person, newName: nil, change: true)
                    await store.refresh()
                }
                return true
            } catch {
                XCTFail("Could not reassign the preview device")
                return false
            }
        }
        let read = await MacRecovery.show(store: store, unlock: unlock) {
            XCTFail("The first person's unlock cannot reveal words")
            return "old words"
        }
        let made = await MacRecovery.make(store: store, unlock: unlock) {
            XCTFail("The first person's unlock cannot replace words")
            return "new words"
        }
        XCTAssertEqual(store.status?.person, original)
        XCTAssertEqual(read, .locked)
        XCTAssertEqual(made, .locked)
    }

    // MARK: Asked first, in the iPhone's words

    func testQuestionsUseTheIPhonesWords() {
        XCTAssertEqual(MacAskFirst.newWordsQuestion, "Make a new recovery code? The old 24 words stop working, for everyone.")
        XCTAssertEqual(MacAskFirst.newWordsButton, "Stop the old words, make new ones")
        XCTAssertEqual(MacAskFirst.removeDevice(name: "Jo's iPhone", household: "The Riveras", adult: false),
                       "Remove Jo's iPhone? It will stop getting anything new from the Riveras. What's on it already stays.")
        XCTAssertEqual(MacAskFirst.removeDevice(name: "Jo's iPhone", household: "The Riveras", adult: true),
                       "Remove Jo's iPhone? It will stop getting anything new from the Riveras. What's on it already stays. "
                       + "If you wrote down the recovery words, they change. You can write the new ones down in Settings.")
        XCTAssertEqual(MacAskFirst.forgetHousehold("The Riveras"), "Remove everything about the Riveras from this Mac?")
        XCTAssertEqual(MacAskFirst.startFresh, "Start fresh on this Mac?")
        XCTAssertEqual(MacAskFirst.deletePage("The furnace"), "Delete the furnace?")
        XCTAssertEqual(MacAskFirst.deletePageWhy(.appliance), "It was added by mistake, so it goes from every phone, with its to-dos and what links to it.")
        XCTAssertEqual(MacAskFirst.deletedNote("The furnace"), "The furnace was deleted.")
        XCTAssertEqual(MacAskFirst.deleteList("Costco"), "Delete Costco? Everything on it goes too.")
        XCTAssertEqual(MacAskFirst.removeChore("Feed the pet"), "Remove Feed the pet? The stars it earned stay.")
        XCTAssertEqual(MacAskFirst.removeReward("Movie night"), "Stop saving for Movie night?")
        XCTAssertEqual(MacAskFirst.takeBackStar(child: "Nora", stars: 1), "Take back Nora's star?")
        XCTAssertEqual(MacAskFirst.takeBackStar(child: "James", stars: 2), "Take back James' 2 stars?")
        XCTAssertEqual(MacAskFirst.removeModel, "Remove the small model from this Mac?")
    }

    func testTheTickedLineSaysWhenAndWho() {
        let at = Moment(WallTime("2026-11-30T07:38")!.date(in: chicago))
        let bySam = ChoreTick(id: "t1", entry: "e1", at: at, by: "sam", screen: nil, device: nil, stars: 1)
        XCTAssertEqual(MacAskFirst.tickedLine(bySam, child: "nora", byName: "Sam", zone: chicago), "Done at 7:38 am, ticked by Sam")
        XCTAssertEqual(MacAskFirst.tickedLine(bySam, child: "sam", byName: "Sam", zone: chicago), "Done at 7:38 am")
    }

    func testDeleteIsOfferedOnlyForWhatWasAddedByMistake() {
        XCTAssertTrue(MacAskFirst.mayDelete(.appliance, childsDevice: false, isMe: false, hasPhone: nil))
        XCTAssertFalse(MacAskFirst.mayDelete(.appliance, childsDevice: true, isMe: false, hasPhone: nil))
        XCTAssertFalse(MacAskFirst.mayDelete(.person, childsDevice: false, isMe: false, hasPhone: true), "someone with a phone moves out")
        XCTAssertFalse(MacAskFirst.mayDelete(.person, childsDevice: false, isMe: true, hasPhone: false))
        XCTAssertFalse(MacAskFirst.mayDelete(.person, childsDevice: false, isMe: false, hasPhone: nil), "not until the devices are read")
        XCTAssertTrue(MacAskFirst.mayDelete(.person, childsDevice: false, isMe: false, hasPhone: false))
    }

    // MARK: A child's Mac

    func testAChildsMacManagesNoOne() {
        XCTAssertFalse(MacChildRules.mayChangeRoleOrLivesHere(childsDevice: true))
        XCTAssertTrue(MacChildRules.mayChangeRoleOrLivesHere(childsDevice: false))
        XCTAssertFalse(MacChildRules.mayLeave(.person, childsDevice: true))
        XCTAssertTrue(MacChildRules.mayLeave(.animal, childsDevice: true))
        XCTAssertFalse(MacChildRules.mayTakeBack(childsDevice: true, cannotChange: false))
        XCTAssertTrue(MacChildRules.mayTakeBack(childsDevice: false, cannotChange: false))
    }

    // MARK: Someone moving out

    func testMovingOutIsNeededWhileTheyHaveADevice() {
        let devices = [device("a", person: "jo", adult: true), device("b", person: "jo", adult: true, removed: true),
                       device("c", person: "me", adult: true, thisDevice: true)]
        XCTAssertTrue(MacMovingOut.needsSteps(person: "jo", devices: devices))
        XCTAssertEqual(MacMovingOut.theirs("jo", in: devices).map(\.device), ["a"])
        XCTAssertFalse(MacMovingOut.needsSteps(person: "grandma", devices: devices))
        XCTAssertFalse(MacMovingOut.needsSteps(person: "me", devices: devices), "never this Mac")
    }

    // MARK: A device's sheet

    func testDeviceSheetSendsOnlyWhatChanged() {
        let s = settings()
        let before = MacDeviceForm(s)
        var after = before
        XCTAssertTrue(MacDeviceForm.isEmpty(after.change(from: before, offersShared: true, canManage: true)), "nothing changed, nothing sent")

        after.lists = false
        let c = after.change(from: before, offersShared: false, canManage: true)
        XCTAssertEqual(c.lists, false)
        XCTAssertNil(c.nightTo, "6:30 am isn't rewritten as 6 am")
        XCTAssertNil(c.nightFrom)
        XCTAssertNil(c.restsAfter)
        XCTAssertNil(c.shared, "this Mac's own sheet never sends shared (the core refuses it)")
    }

    func testDeviceSheetNeverSendsSharedForThisDeviceOrAGrownUps() {
        XCTAssertFalse(MacDeviceForm.offersShared(isThisDevice: true, adult: false, canManage: true))
        XCTAssertFalse(MacDeviceForm.offersShared(isThisDevice: false, adult: true, canManage: true))
        XCTAssertFalse(MacDeviceForm.offersShared(isThisDevice: false, adult: false, canManage: false))
        XCTAssertTrue(MacDeviceForm.offersShared(isThisDevice: false, adult: false, canManage: true))
        let before = MacDeviceForm(settings())
        var after = before
        after.shared = true
        XCTAssertNil(after.change(from: before, offersShared: false, canManage: true).shared)
        XCTAssertEqual(after.change(from: before, offersShared: true, canManage: true).shared, true)
    }

    func testRestsAfterOffersWhatTheCoreTakes() {
        XCTAssertEqual(MacDeviceForm.restChoices, [1, 2, 5, 10, 15, 30, 60])
        XCTAssertTrue(MacDeviceForm.restChoices.allSatisfy { (1...120).contains($0) }, "no Never: the core takes 1 to 120")
        XCTAssertEqual(MacDeviceForm.restChoices(including: 45), [1, 2, 5, 10, 15, 30, 45, 60])
        XCTAssertEqual(MacDeviceForm.minutes(1), "1 minute")
        XCTAssertEqual(MacDeviceForm.minutes(60), "An hour")
    }

    func testNightTimesKeepTheirMinutes() {
        for m in [0, 6 * 60 + 30, 21 * 60 + 45, 23 * 60 + 59] {
            XCTAssertEqual(MacDeviceForm.minutes(of: MacDeviceForm.date(m)), m)
        }
    }

    // MARK: Editing a page

    func testEditKeepsWhatWasntTouched() {
        XCTAssertEqual(MacEditDiff.word("", was: ""), .keep, "a kind nobody chose stays not said")
        XCTAssertEqual(MacEditDiff.word("dog", was: "dog"), .keep)
        XCTAssertEqual(MacEditDiff.word("cat", was: "dog"), .set("cat"))
        XCTAssertEqual(MacEditDiff.word("", was: "adult"), .clear, "Not said")
        XCTAssertEqual(MacEditDiff.text(" 555-0100 ", was: "555-0100"), .keep)
        XCTAssertEqual(MacEditDiff.text("", was: "555-0100"), .clear)
        XCTAssertEqual(MacEditDiff.bool(true, was: true), .keep)
        XCTAssertEqual(MacEditDiff.bool(false, was: true), .set(false))
        XCTAssertEqual(MacEditDiff.partialDate("2018-05-09", was: "2018-05-09"), .keep)
    }

    func testAHelpersJobIsOneOfTheCoresWords() {
        // The core's PROVIDER_DOES (crates/core/src/schema.rs), every one offered.
        let core = ["vet", "groomer", "doctor", "dentist", "school", "childcare", "insurer", "internet", "electricity", "gas", "water",
                    "phone", "landscaping", "cleaning", "mechanic", "plumber", "electrician", "handyman", "heating_and_cooling", "other"]
        XCTAssertEqual(Set(MacHelperJobs.all.map(\.id)), Set(core))
        XCTAssertEqual(MacHelperJobs.all.count, core.count)
        XCTAssertEqual(MacHelperJobs.known("Vet"), "vet")
        XCTAssertNil(MacHelperJobs.known("Dog walker"), "typed words the core refuses aren't offered")
        XCTAssertEqual(MacHelperJobs.addButton("vet"), "Add as vet")
        XCTAssertEqual(MacHelperJobs.addButton("heating_and_cooling"), "Add as heating and cooling")
        XCTAssertEqual(MacHelperJobs.addButton("other"), "Add")
    }

    // MARK: Home's questions

    func testSkipMovesAQuestionToTheEndOnThisMacOnly() throws {
        let qs = try ["vet", "dentist", "internet"].map { id in
            try CoreJSON.decoder.decode(GuidedQuestion.self, from: Data(#"{"id": "\#(id)", "ask": "Who's your \#(id)?", "answer": "provider", "choices": []}"#.utf8))
        }
        var skipped = MacQuestionSkips.skip("vet", in: [])
        XCTAssertEqual(MacQuestionSkips.order(qs, skipped: skipped).map(\.id), ["dentist", "internet", "vet"])
        skipped = MacQuestionSkips.skip("dentist", in: skipped)
        XCTAssertEqual(MacQuestionSkips.order(qs, skipped: skipped).map(\.id), ["internet", "vet", "dentist"])
        skipped = MacQuestionSkips.answered("vet", in: skipped)
        XCTAssertEqual(skipped, ["dentist"])
    }

    // MARK: Editing an event (the iPhone's NewEventSheet rules, shared: EventTimes, RepeatWords, EventClock.ownChange)

    func testAnAllDayEventKeepsItsLength() throws {
        let oneDay = item("2026-12-05", "2026-12-06", allDay: true)
        let extra = EventTimes.extraDays(starts: oneDay.startTime, ends: oneDay.endTime)
        XCTAssertEqual(extra, 0)
        let t = try XCTUnwrap(EventTimes.times(day: day("2026-12-05"), allDay: true, start: (9, 0), end: (10, 0), extraDays: extra))
        XCTAssertEqual(t.ends, .day(day("2026-12-06")), "saving untouched doesn't make it longer")

        let trip = item("2026-12-05", "2026-12-08", allDay: true)
        let tripExtra = EventTimes.extraDays(starts: trip.startTime, ends: trip.endTime)
        let tt = try XCTUnwrap(EventTimes.times(day: day("2026-12-05"), allDay: true, start: (9, 0), end: (10, 0), extraDays: tripExtra))
        XCTAssertEqual(tt.ends, .day(day("2026-12-08")))
    }

    func testTheOpenedEventDraftKeepsUnfamiliarRepeatsUntilAnExplicitChoice() throws {
        let r = rule("weekly", interval: 2, weekdays: ["monday", "thursday"], until: day("2027-03-09"))
        let later = item("2026-12-14T16:07", "2026-12-14T17:07", repeats: r)
        let opened = EventDraft(editing: later)
        var draft = opened
        XCTAssertNil(draft.repeats)
        XCTAssertNil(draft.missing(later))
        draft.forWhom = ["jo"]
        XCTAssertNotEqual(opened, draft)
        let unchanged = try XCTUnwrap(draft.event(editing: later))
        XCTAssertNil(EventClock.ownChange(later, unchanged, repeats: draft.repeats).time)
        draft.forWhom = []
        XCTAssertEqual(draft, opened)
        draft.moveStart(to: (23, 30))
        XCTAssertNotEqual(opened, draft)
        XCTAssertEqual(draft.missing(later), "Choose how it repeats")
        XCTAssertNil(draft.event(editing: later))
        draft.repeats = .weekly
        let changed = try XCTUnwrap(draft.event(editing: later))
        XCTAssertEqual(changed.ends.description, "2026-12-15T00:30")
        XCTAssertEqual(changed.repeats, "FREQ=WEEKLY")
    }

    func testSavingAnEditSendsOnlyWhatChanged() throws {
        // Every 2 weeks on Monday and Thursday until March 9: a rule the form can't say.
        let r = rule("weekly", interval: 2, weekdays: ["monday", "thursday"], until: day("2027-03-09"))
        let later = item("2026-12-14T16:00", "2026-12-14T17:00", repeats: r)
        XCTAssertNil(RepeatWords.choice(r, start: day("2026-12-14")))
        let t = try XCTUnwrap(EventTimes.times(day: day("2026-12-14"), allDay: false, start: (16, 0), end: (17, 0)))
        let new = NewEvent(title: "Swim lessons", starts: t.starts, ends: t.ends, allDay: false, timeZone: nil, repeats: nil, place: nil)
        let c = EventClock.ownChange(later, new, repeats: nil)
        XCTAssertEqual(c.title, .set("Swim lessons"))
        XCTAssertNil(c.time, "a later occurrence opened doesn't move the series")
        XCTAssertEqual(c.repeats, .keep, "its days and end are kept")
        XCTAssertEqual(c.place, .keep)

        // Moving the time saves the whole time with the repeat chosen (the form waits for one: "Choose how it repeats").
        let moved = try XCTUnwrap(EventTimes.times(day: day("2026-12-14"), allDay: false, start: (16, 30), end: (17, 30)))
        let movedNew = NewEvent(title: "Swim practice", starts: moved.starts, ends: moved.ends, allDay: false, timeZone: nil, repeats: EventRepeat.weekly.pattern, place: nil)
        XCTAssertTrue(EventClock.timeChanged(later, movedNew))
        let chosen = EventClock.ownChange(later, movedNew, repeats: .weekly)
        XCTAssertEqual(chosen.time?.repeats, "FREQ=WEEKLY")
        XCTAssertNil(chosen.time?.timeZone, "an event follows the household's zone")
    }

    func testARepeatTheFormCanSayIsntResent() throws {
        let weekly = item("2026-12-14T16:00", "2026-12-14T17:00", repeats: rule("weekly"))
        XCTAssertEqual(RepeatWords.choice(rule("weekly"), start: day("2026-12-14")), .weekly)
        XCTAssertNil(RepeatWords.choice(rule("weekly", count: 12), start: day("2026-12-14")), "a count is never dropped")
        let t = try XCTUnwrap(EventTimes.times(day: day("2026-12-14"), allDay: false, start: (16, 0), end: (17, 0)))
        let new = NewEvent(title: "Swim practice", starts: t.starts, ends: t.ends, allDay: false, timeZone: nil, repeats: "FREQ=WEEKLY", place: nil)
        let same = EventClock.ownChange(weekly, new, repeats: .weekly)
        XCTAssertEqual(same.title, .keep)
        let never = EventClock.ownChange(weekly, new, repeats: .never)
        XCTAssertEqual(never.repeats, .clear)
    }

    // MARK: A repeating to-do (the iPhone's TodoWhen and New to-do's hint, shared)

    func testARepeatingToDoAlwaysHasADay() throws {
        let every = try XCTUnwrap(Length(8, .weeks))
        XCTAssertEqual(TodoForm.missing(title: "Groomer", kind: .repeats, hasEvent: false, hasTodo: false, every: every, when: nil),
                       "Say when it was last done, or Not sure", "Add waits for a last time or Not sure")
        let last = TodoWhen.repeats(every: every, lastDone: day("2026-10-03"), firstDue: nil).timing
        XCTAssertEqual(last.timing, .repeats(every: every, firstDue: nil))
        XCTAssertEqual(last.lastDone, day("2026-10-03"))
        let unsure = TodoWhen.repeats(every: every, lastDone: nil, firstDue: day("2026-12-01")).timing
        XCTAssertEqual(unsure.timing, .repeats(every: every, firstDue: day("2026-12-01")))
        XCTAssertNil(unsure.lastDone)
        XCTAssertEqual(TodoWhen.none.timing.timing, Timing.none)
    }
}

import SwiftUI

// Setup's places to look at (App/Places.swift): a name, and how to open it. `router.lookAs` shows a state other than
// the phone's own, so setup can be looked at on a phone that's set up; the meet-* places put the Riveras' draft on
// the cast page at one beat.
enum SetupPlaces: PlaceArea {
    static let names = ["setup", "removed", "restored", "calendars", "invite",
                        "meet-household", "meet-self-picture", "meet-child-picture", "meet-pet-picture", "calendars-list", "meet-who", "meet-role", "meet-picture", "meet-pets", "meet-carkind",
                        "week", "join", "join-which", "recover", "waiting"]

    static func open(_ name: String, router: Router) -> Bool {
        let model = SetupModel.shared
        switch name {
        case "setup": router.lookAs = .notSetUp; model.stage = .start
        case "removed": router.lookAs = .removed
        case "restored": router.lookAs = .needsInvite
        case "calendars": router.place = .today; router.sheet = .calendars
        case "invite": router.place = .today; router.sheet = .invite
        case "week": router.lookAs = .notSetUp; model.stage = .week
        case "join": router.lookAs = .notSetUp; model.stage = .join
        case "join-which":
            router.lookAs = .notSetUp
            model.stage = .join
            model.joinResume = .which
        case "recover": router.lookAs = .notSetUp; model.stage = .recover
        #if DEBUG
        case "waiting": WaitingForCopyView.offersHoldForWalks = true; router.place = .today; router.sheet = .waitingForCopy
        #endif
        case "calendars-list":
            #if DEBUG
            CalendarsFlow.startOnList = true
            #endif
            router.place = .today; router.sheet = .calendars
        default:
            guard name.hasPrefix("meet-"), let draft = SetupSamples.draft(at: String(name.dropFirst(5))) else { return false }
            router.lookAs = .notSetUp
            model.draft = draft
            model.stage = .meet
        }
        return true
    }
}

/// The Riveras as setup would hold them part-way, for places and previews.
enum SetupSamples {
    static func draft(at beat: String) -> SetupDraft? {
        var d = SetupDraft()
        d.nameHousehold("The Riveras")
        if beat == "household" { d = SetupDraft(); return d }
        d.addMe("Sam")
        if beat == "self-picture" { return d }
        d.setPicture(d.me!.id, .face("person-04"))
        d.addPerson("Jo")
        let jo = d.cast[1].id
        if beat == "role" { return d }
        d.setRole(jo, "adult")
        if beat == "picture" { return d }
        d.setPicture(jo, .face("person-07"))
        d.addPerson("Eli")
        d.setRole(d.cast[2].id, "child")
        if beat == "child-picture" { return d }
        d.setPicture(d.cast[2].id, .face("person-01"))
        d.addPerson("Nora")
        d.setRole(d.cast[3].id, "child")
        d.setPicture(d.cast[3].id, nil)
        if beat == "who" { return d }
        d.thatsEveryone()
        if beat == "pets" { return d }
        d.answerPets(true)
        d.addPet("Biscuit")
        d.setPetKind(d.cast[4].id, "dog")
        if beat == "pet-picture" { return d }
        d.setPicture(d.cast[4].id, .face("animal-01"))
        d.answerMorePets(false)
        d.answerCars(true)
        d.addCar("The Honda")
        if beat == "carkind" { return d }
        return nil
    }

    static let link = InviteLink(invite: "hf1-0000-0000-00")
}

import SwiftUI
import XCTest
@testable import Homefellow

// Home's unit tests: the logic in this folder (the words, the details and their saves, the questions' order,
// the date wheels, Coming up, adding, Edit, search), with no screen and no core. Each is a plain comparison
// with the design's words. Run with `python3 harness/app.py test`.

final class HomeLogicTests: XCTestCase {
    func testHomeLogic() {
        let results = HomeChecks.run()
        XCTAssertGreaterThan(results.count, 80)
        for r in results { XCTAssertTrue(r.passed, "\(r.name): \(r.detail)") }
    }
}

enum HomeChecks {
    struct Result: Identifiable {
        let id = UUID()
        let name: String
        let passed: Bool
        let detail: String
    }

    static func run() -> [Result] {
        var out: [Result] = []
        func check<T: Equatable>(_ name: String, _ got: T, _ want: T) {
            out.append(Result(name: name, passed: got == want, detail: got == want ? "" : "got \(got), want \(want)"))
        }
        let today = Day(year: 2026, month: 11, day: 24)!

        // Dates in the design's words.
        check("birthday without a year", HomeWords.partialDate(PartialDate("--03-03")!), "March 3")
        check("birthday with a year", HomeWords.partialDate(PartialDate("2018-05-09")!), "May 9, 2018")
        check("born a month", HomeWords.partialDate(PartialDate("2022-06")!), "June 2022")
        check("installed a year", HomeWords.partialDate(PartialDate("2019")!), "2019")
        check("a whole day", HomeWords.fullDay(Day(year: 2027, month: 3, day: 31)!), "March 31, 2027")
        check("a note this year", HomeWords.noteDay(Day(year: 2026, month: 10, day: 3)!, today: today), "October 3")
        check("a note last year", HomeWords.noteDay(Day(year: 2025, month: 10, day: 3)!, today: today), "October 3, 2025")
        check("every 3 months", HomeWords.length(Length(3, .months)!), "Every 3 months")
        check("every week", HomeWords.length(Length(1, .weeks)!), "Every week")

        // Values.
        check("masked account", HomeWords.masked("1234 4471"), "••••4471")
        check("short account wholly masked", HomeWords.masked("4471"), "••••")
        check("account detail is masked", HomeWords.value(ShownDetail(id: "account", label: "Account", value: .text("998844471"), valueLabel: nil)), "••••4471")
        check("a word's other", HomeWords.value(ShownDetail(id: "kind", label: "Kind", value: .text("other"), valueLabel: "Other")), "Something else")
        check("nothing said", HomeWords.value(ShownDetail(id: "breed", label: "Breed", value: .null, valueLabel: nil)), nil as String?)
        check("blank is nothing said", HomeWords.value(ShownDetail(id: "breed", label: "Breed", value: .text("  "), valueLabel: nil)), nil as String?)
        check("a rabies date", HomeWords.value(ShownDetail(id: "rabies_shot_due", label: "Rabies shot due", value: .text("2027-03-31"), valueLabel: nil, valueKind: "day")), "March 31, 2027")
        check("a year number", HomeWords.value(ShownDetail(id: "year", label: "Year", value: .number(2019), valueLabel: nil)), "2019")

        // Summaries and second lines.
        let biscuit = page(.animal, columns: [("kind", .text("dog"), "Dog"), ("breed", .text("Beagle"), nil), ("born", .text("2022-06"), nil)])
        check("Biscuit's summary", PageSummary.line(biscuit, today: today), "Beagle, 4 years old.")
        let dog = page(.animal, columns: [("kind", .text("dog"), "Dog")])
        check("a dog with nothing else", PageSummary.line(dog, today: today), "Dog.")
        let honda = page(.vehicle, columns: [("kind", .text("car"), "Car"), ("make", .text("Honda"), nil), ("model", .text("CR-V"), nil), ("year", .number(2019), nil)])
        _ = honda
        let hondaRow = EntitySummary(id: "h", name: "The Honda", picture: nil, kind: "car", kindLabel: "Car", entityType: .vehicle, year: 2019, make: "Honda", model: "CR-V")
        check("the Honda's line", HomeLines.line(hondaRow), "2019 Honda CR-V")
        check("a car with nothing else said", HomeLines.line(EntitySummary(id: "c", name: "The van", picture: nil, kind: "car", kindLabel: "Car", entityType: .vehicle)), "Car")
        let furnace = page(.appliance, columns: [("kind", .text("furnace"), "Furnace"), ("make", .text("Carrier"), nil), ("location", .text("basement"), nil)])
        _ = furnace
        let furnaceRow = EntitySummary(id: "f", name: "The furnace", picture: nil, kind: "furnace", kindLabel: "Furnace", entityType: .appliance, make: "Carrier", location: "basement")
        check("the furnace's line", HomeLines.line(furnaceRow), "Carrier, in the basement")
        let pawsRow = EntitySummary(id: "p", name: "Paws & Claws", picture: nil, kind: "vet", kindLabel: "Vet", entityType: .provider,
                                    jobs: [job("Biscuit", "vet", other: "b"), job("Biscuit", "groomer", other: "b")])
        check("a provider's line from its jobs", HomeLines.line(pawsRow), "Biscuit's vet and groomer")
        check("a dog's line is its breed", HomeLines.line(EntitySummary(id: "b", name: "Biscuit", picture: nil, kind: "dog", kindLabel: "Dog", entityType: .animal, breed: "Beagle")), "Beagle")
        // No longer here comes from the lists, the same on every phone: the Honda sold on Jo's phone shows on Sam's.
        var fromJo = HomeLists.empty
        fromJo.people = [EntitySummary(id: "s", name: "Sam", picture: nil, kind: "adult", kindLabel: "Adult", entityType: .person, livesHere: true),
                         EntitySummary(id: "g", name: "Gran", picture: nil, kind: "adult", kindLabel: "Adult", entityType: .person, livesHere: false)]
        fromJo.gone = [EntitySummary(id: "h", name: "The Honda", picture: "thing-vehicle-suv", kind: "car", kindLabel: "Car", entityType: .vehicle,
                                     left: Left(on: "2026-10-03", why: "sold", whyLabel: "Sold"))]
        check("gone, with its reason and day", fromJo.gone.map { $0.map(HomeLines.goneLine) }, [Optional("Sold, October 3, 2026")])
        check("gone keeps its picture for search", HomeLines.find("h", in: fromJo)?.picture, "thing-vehicle-suv")
        check("a reason typed elsewhere is shown as typed", HomeWords.reason(Left(on: nil, why: "Given to the neighbours", whyLabel: nil)), "Given to the neighbours")
        check("Gran lives elsewhere", HomeLines.away(fromJo).map(\.id), ["g"])
        check("the portraits leave Gran out", HomeLines.family(fromJo).map(\.id), ["s"])
        check("a place that says where", HomeWords.whereItIs("under the stairs"), "under the stairs")
        check("a place with the", HomeWords.whereItIs("the garage"), "in the garage")
        let sam = page(.person, columns: [("role", .text("adult"), "Adult"), ("birthday", .text("--09-14"), nil)])
        check("Sam's summary", PageSummary.line(sam, today: today), "Birthday September 14.")
        let soldCar = page(.vehicle, columns: [], left: Left(on: "2026-10-03", why: "sold", whyLabel: "Sold"))
        check("a gone car", HomeWords.goneLine(soldCar.left!), "No longer here since October 3, 2026. Sold.")
        let paws = [job("Biscuit", "vet", other: "b"), job("Biscuit", "groomer", other: "b")]
        check("Paws & Claws' line", HomeWords.providerLine(paws, does: "Vet"), "Biscuit's vet and groomer")
        check("internet for everyone", HomeWords.providerLine([job("the household", "internet", other: nil)], does: "Internet"), "Internet")
        check("one dentist for two", HomeWords.providerLine([job("Eli", "dentist", other: "e"), job("Nora", "dentist", other: "n")], does: nil), "Eli and Nora's dentist")
        check("nobody yet", HomeWords.providerLine([], does: "Vet"), "Vet")
        check("jobs in the taps' order", HomeWords.jobRows([job("Biscuit", "groomer", other: "b"), job("Biscuit", "vet", other: "b")]).first?.line, "Vet and groomer")
        let rows = HomeWords.jobRows(paws)
        check("one row per provider", rows.count, 1)
        check("its jobs", rows.first?.line, "Vet and groomer")
        check("its uses kept", rows.first?.uses.count, 2)
        check("looks after line", HomeWords.looksAfterLine(name: "Biscuit", jobs: "Vet and groomer"), "Biscuit, vet and groomer")
        check("three in a list", HomeWords.list(["a", "b", "c"]), "a, b and c")

        // Adding.
        check("add button", HomeWords.addButton("Biscuit"), "Add Biscuit")
        check("add button for a long name", HomeWords.addButton("The big green recycling bin"), "Add it")
        check("pet taps", HomeWords.kindTaps(.pet).map(\.label), ["Dog", "Cat", "Bird", "Fish", "Rabbit", "Something else"])
        check("car taps", HomeWords.kindTaps(.carOrBike).count, 6)
        check("home taps cover every appliance kind", Set(HomeWords.kindTaps(.somethingAtHome).map(\.id)),
              Set((ApplianceKinds.all + [ApplianceKinds.other]).map(\.id)))
        check("helper taps", HomeWords.kindTaps(.someoneWhoHelps).count, 20)
        check("the car's face", HomeWords.vehicleFace("bicycle"), "vehicle-bike")
        let pet = HomeAdding.newEntity(type: .animal, name: " Biscuit ", kind: "dog", livesHere: true, face: "animal-01",
                                       values: ["breed": .text("Beagle"), "born": .partial(PartialDate("2022-06")!), "phone": .text("x")])
        check("new pet's name", pet.name, "Biscuit")
        check("new pet's fields", pet.fields, .animal(AnimalFields(kind: .set("dog"), breed: .set("Beagle"), born: .set(PartialDate("2022-06")!))))
        let gran = HomeAdding.newEntity(type: .person, name: "Gran", kind: "adult", livesHere: false, face: nil, values: [:])
        check("Gran lives elsewhere", gran.fields, .person(PersonFields(role: .set("adult"), livesHere: .set(false))))
        let found = [Found(id: "1", name: "Dr. Lee", matched: "Dr Lee", entityType: .provider, kind: "dentist", gone: true, score: 100),
                     Found(id: "2", name: "Dr. Lee", matched: "Dr Lee", entityType: .provider, kind: "dentist", gone: false, score: 98),
                     Found(id: "3", name: "Dr. Leo", matched: "Dr Leo", entityType: .provider, kind: nil, gone: false, score: 60)]
        check("already here skips the gone", HomeAdding.already(found)?.id, "2")
        check("a weak match isn't already here", HomeAdding.already([found[2]])?.id, nil as String?)

        // Details and their saves.
        check("a dog's page lists", HomeDetails.known(biscuit).map(\.id), ["kind", "breed", "born"])
        check("a person's details", HomeDetails.listed(.person), ["birthday", "phone", "email"])
        check("born is picked as a partial date", HomeDetailControl.of(kind: "day_optional", id: "born"), .partial)
        check("birthday has the wheels", HomeDetailControl.of(kind: "day_year_optional", id: "birthday"), .birthday)
        check("an unknown kind is words", HomeDetailControl.of(kind: "row", id: "x"), .text(.plain))
        check("a whole day", HomeDetailControl.of(kind: "day", id: "inspection_due"), .day)
        check("a year", HomeDetailControl.of(kind: "number", id: "year"), .year)
        check("a choice", HomeDetailControl.of(kind: "choice", id: "fuel"), .choice)
        check("rabies is a day", HomeDetailControl.of(ShownDetail(id: "rabies_shot_due", label: "", value: .null, valueLabel: nil, valueKind: "day")), .day)
        check("phone keyboard", HomeDetailControl.of(kind: "text", id: "phone"), .text(.phone))
        check("a column save", HomeDetails.save(type: .animal, id: "breed", value: .text(" Beagle ")), .column(.animal(AnimalFields(breed: .set("Beagle")))))
        check("blank empties", HomeDetails.save(type: .animal, id: "breed", value: .text("  ")), .column(.animal(AnimalFields(breed: .clear))))
        check("a typed save", HomeDetails.save(type: .animal, id: "rabies_shot_due", value: .day(Day(year: 2027, month: 3, day: 31)!)),
              .typed(key: "rabies_shot_due", value: .text("2027-03-31")))
        check("a typed removal", HomeDetails.save(type: .animal, id: "microchip", value: .clear), .typed(key: "microchip", value: nil))
        check("a year save", HomeDetails.save(type: .vehicle, id: "year", value: .number(2019)), .column(.vehicle(VehicleFields(year: .set(2019)))))
        check("a date for a phone doesn't fit", HomeDetails.save(type: .person, id: "phone", value: .day(today)), nil as HomeDetailSave?)
        check("a free save", HomeDetails.saveFree(name: " Favourite toy ", value: "the green ball"), .free(name: "Favourite toy", value: "the green ball"))
        check("a free removal", HomeDetails.saveFree(name: "Shoe size", value: " "), .free(name: "Shoe size", value: nil))
        check("a free with no name", HomeDetails.saveFree(name: " ", value: "3"), nil as HomeDetailSave?)
        check("current birthday", HomeDetails.current(ShownDetail(id: "birthday", label: "", value: .text("--03-03"), valueLabel: nil, valueKind: "day_year_optional")), .partial(PartialDate("--03-03")!))
        check("current length", HomeDetails.current(ShownDetail(id: "oil_change_every", label: "", value: .text("P3M"), valueLabel: nil, valueKind: "length")), .length(Length(3, .months)!))
        let days = HomeDetails.current(ShownDetail(id: "oil_change_every", label: "", value: .text("P90D"), valueLabel: nil, valueKind: "length"))
        check("current interval keeps days", days, .length(Length(90, .days)!))
        check("a saved interval keeps days", HomeDetails.save(type: .vehicle, id: "oil_change_every", value: days),
              .typed(key: "oil_change_every", value: .text("P90D")))
        check("Edit's changes", HomeEditing.changed(start: ["make": .text("Honda"), "model": .clear], now: ["make": .text("Honda"), "model": .text("CR-V")],
                                                    order: ["make", "model"]).map(\.id), ["model"])

        // The date wheels.
        check("birthday needs a day", DateDraft(month: 3).date(.birthday), nil as PartialDate?)
        check("birthday with no year", DateDraft(month: 3, day: 3).date(.birthday), PartialDate("--03-03"))
        check("born, just a year", DateDraft(year: 2022).date(.partial), PartialDate("2022"))
        check("born, a month", DateDraft(month: 6, year: 2022).date(.partial), PartialDate("2022-06"))
        check("partial needs a year", DateDraft(month: 6).date(.partial), nil as PartialDate?)
        check("February 29 with no year", DateDraft.days(month: 2, year: nil), 29)
        check("February 2027", DateDraft.days(month: 2, year: 2027), 28)
        var d = DateDraft(month: 1, day: 31, year: 2027)
        d.month = 2
        d.fit()
        check("a day February doesn't have goes", d.day, nil as Int?)

        // Home's questions.
        let pets = GuidedQuestion(id: "pets", ask: "Do you have any pets?", answer: "none_or_names", no: "No pets", hint: nil, choices: [])
        let vet = GuidedQuestion(id: "vet", ask: "Who's your vet?", answer: "provider", no: "We don't have a vet", hint: nil, choices: [])
        let net = GuidedQuestion(id: "internet", ask: "Who's your internet with?", answer: "provider", no: "No internet", hint: nil, choices: [])
        var withDog = HomeLists.empty
        withDog.animals = [EntitySummary(id: "b", name: "Biscuit", picture: nil, kind: "dog", kindLabel: "Dog")]
        check("no pets question while a dog is here", HomeQuestions.cards([pets, vet], lists: withDog).map(\.ask), ["Any more pets?", "Who's your vet?"])
        withDog.animalsList = "complete"
        check("a complete list asks nothing more", HomeQuestions.cards([pets, vet], lists: withDog).map(\.id), ["vet"])
        check("an empty home asks the core's words", HomeQuestions.cards([pets], lists: .empty).map(\.ask), ["Do you have any pets?"])
        var memory = HomeQuestionMemory()
        let cards = HomeQuestions.cards([pets, vet, net], lists: .empty)
        check("first card", HomeQuestions.current(cards, memory: memory, today: today)?.id, "pets")
        memory.skip("pets", today: today)
        check("skip moves on", HomeQuestions.current(cards, memory: memory, today: today)?.id, "vet")
        check("the skipped are More questions", HomeQuestions.skipped(cards, memory: memory).map(\.id), ["pets"])
        memory.answered("vet", today: today)
        memory.answered("internet", today: today)
        check("a skip doesn't count toward three", memory.mayAsk(today: today), true)
        check("two answered, the skipped one waits in More questions", HomeQuestions.more(cards, memory: memory, today: today).map(\.id), ["pets"])
        var three = HomeQuestionMemory()
        three.answered("a", today: today); three.answered("b", today: today)
        check("two answers, still asking", three.mayAsk(today: today), true)
        three.answered("c", today: today)
        check("three answers, then no more on the card", HomeQuestions.current(cards, memory: three, today: today)?.id, nil as String?)
        check("after three, More questions holds the rest", HomeQuestions.more(cards, memory: three, today: today).map(\.id), ["pets", "vet", "internet"])
        check("the next day asks again", memory.mayAsk(today: today.adding(days: 1)), true)
        let lee = EntitySummary(id: "l", name: "Dr. Lee", picture: nil, kind: "dentist", kindLabel: "Dentist")
        let pc = EntitySummary(id: "p", name: "Paws & Claws", picture: nil, kind: "vet", kindLabel: "Vet")
        check("only the vets for the vet", HomeQuestions.offered([lee, pc], for: "vet").map(\.id), ["p"])
        let two = [WhomChoice(id: "b", name: "Biscuit"), WhomChoice(id: "m", name: "Mittens")]
        check("a typed provider", HomeQuestions.providerAnswer(existing: nil, name: " Paws & Claws ", choices: [], chosen: []).map(String.init(describing:)),
              String(describing: GuidedAnswer.provider(existing: nil, name: "Paws & Claws", forWhom: [])))
        check("several pets, none chosen", HomeQuestions.providerAnswer(existing: "p", name: "", choices: two, chosen: []) == nil, true)
        check("several pets in the question's order", HomeQuestions.providerAnswer(existing: "p", name: "", choices: two, chosen: ["m", "b"]).map(String.init(describing:)),
              String(describing: GuidedAnswer.provider(existing: "p", name: nil, forWhom: ["b", "m"])))
        check("nothing typed answers nothing", HomeQuestions.providerAnswer(existing: nil, name: "  ", choices: [], chosen: []) == nil, true)


        // Words that broke: names that start with The, possessives, a job of Something else.
        check("in a sentence, The is lower case", HomeWords.inSentence("The furnace"), "the furnace")
        check("a name with no article is kept", HomeWords.inSentence("Biscuit"), "Biscuit")
        check("Theo isn't an article", HomeWords.inSentence("Theo"), "Theo")
        check("search's prompt", HomeSearch.prompt("The Riveras"), "Search the Riveras' home")
        check("a possessive", HomeWords.possessive("Biscuit"), "Biscuit's")
        check("someone's room", HomeWords.whereItIs("Jo's room"), "in Jo's room")
        check("someone's room, curly", HomeWords.whereItIs("Jo’s room"), "in Jo’s room")
        check("a capitalised place", HomeWords.whereItIs("Basement"), "in the basement")
        check("the garage", HomeWords.whereItIs("The garage"), "in the garage")
        check("only something else", HomeWords.providerLine([job("Biscuit", "other", other: "b")], does: "Vet"), "For Biscuit")
        check("something else beside a job", HomeWords.providerLine([job("Biscuit", "vet", other: "b"), job("Biscuit", "other", other: "b")], does: nil), "Biscuit's vet")
        check("a job for The Honda", HomeWords.providerLine([job("The Honda", "insurer", other: "h")], does: nil), "The Honda's insurer")
        check("two, one of them The Honda", HomeWords.providerLine([job("Jo's bike", "mechanic", other: "j"), job("The Honda", "mechanic", other: "h")], does: nil),
              "Jo's bike and the Honda's mechanic")
        check("something else for everyone", HomeWords.providerLine([job("the household", "other", other: nil)], does: nil), "For the whole household")
        check("three names", HomeWords.providerLine([job("Eli", "dentist", other: "e"), job("Nora", "dentist", other: "n"), job("Sam", "dentist", other: "s")], does: nil),
              "Eli, Nora and Sam's dentist")
        check("more about the Honda", HomeWords.moreAbout("The Honda"), "More about the Honda")
        check("more about them, for someone", HomeWords.moreAbout("", person: true), "More about them")
        check("more about it", HomeWords.moreAbout(""), "More about it")
        check("sheet titles", HomeAddition.allCases.map(HomeWords.addTitle), ["New person", "New pet", "New car or bike", "Something at home", "Someone who helps"])
        check("a dentist's other name", HomeWords.otherNamePlaceholder(.provider, kind: "dentist"), "the dentist")
        check("a person's other name", HomeWords.otherNamePlaceholder(.person, kind: "adult"), "A nickname")
        check("a water heater's other name", HomeWords.otherNamePlaceholder(.appliance, kind: "water_heater"), "the water heater")
        check("a grown-up in the picker", HomeWords.whatItIs(.person, EntitySummary(id: "s", name: "Sam", picture: nil, kind: "adult", kindLabel: "Adult")), "Grown-up")
        check("a child in the picker", HomeWords.whatItIs(.person, EntitySummary(id: "e", name: "Eli", picture: nil, kind: "child", kindLabel: "Child")), "Child")
        check("nothing found", HomeSearch.nothing(" Dr Lee "), "Nothing matches “Dr Lee”.")
        check("a provider in search shows Home's line", HomeSearch.line(Found(id: "p", name: "Paws & Claws", matched: "Paws and Claws", entityType: .provider, kind: "vet", gone: false, score: 98),
                                                                        kindLabel: "Biscuit's vet and groomer"), "Biscuit's vet and groomer")
        check("same words aren't a match to show", HomeWords.sameWords("Paws and Claws", "Paws & Claws"), true)
        check("what was missed after adding", HomeAdding.notSaved(name: "Biscuit", missed: ["microchip", "photo"]),
              "Biscuit was added, but the microchip and the photo weren't saved.")
        check("one thing missed", HomeAdding.notSaved(name: "Biscuit", missed: ["photo"]), "Biscuit was added, but the photo wasn't saved.")
        check("what for, as vet", HomeLooksAfter.addButton("vet"), "Add as vet")
        check("what for, something else", HomeLooksAfter.addButton("other"), "Add")

        // The question about the one it's for: the core names it, and the app shows the core's words as they come.
        let named = GuidedQuestion(id: "vet", ask: "Who's Biscuit's vet?", answer: "provider", no: "No vet", hint: nil, choices: [])
        check("the core's named question is shown as it comes", HomeQuestions.ask(.core(named), lists: .empty), "Who's Biscuit's vet?")

        // Who set this.
        let byJo = SetBy(by: Whom(entity: "j", name: "Jo"), how: "person", actor: nil, at: Moment(.now), on: Day(year: 2026, month: 11, day: 3), entry: "e")
        check("set by Jo", HomeWords.setBy(byJo, today: today), "Set by Jo on November 3")
        let byCalendar = SetBy(by: nil, how: "calendar", actor: "calendar:x", at: Moment(.now), on: nil, entry: "e")
        check("from the calendar", HomeWords.setBy(byCalendar, today: today), "From the calendar")
        let byRule = SetBy(by: nil, how: "rule", actor: "rule:x", at: Moment(.now), on: nil, entry: "e")
        check("a rule says nothing", HomeWords.setBy(byRule, today: today), nil as String?)


        // Fit the name of a household item into a sentence.
        check("a thing named by its kind", HomeWords.inSentence("Washing machine", type: .appliance, kind: "washer"), "the washing machine")
        check("a kind's own word", HomeWords.inSentence("Fridge", type: .appliance, kind: "fridge"), "the fridge")
        check("a car by its make", HomeWords.inSentence("Skoda", type: .vehicle, kind: "car"), "the Skoda")
        check("The keeps lower case", HomeWords.inSentence("The furnace", type: .appliance, kind: "furnace"), "the furnace")
        check("a possessive keeps itself", HomeWords.inSentence("Jo's bike", type: .vehicle, kind: "bicycle"), "Jo's bike")
        check("a pet keeps its name", HomeWords.inSentence("Biscuit", type: .animal, kind: "dog"), "Biscuit")
        check("a company keeps its name", HomeWords.inSentence("Paws & Claws", type: .provider, kind: "vet"), "Paws & Claws")
        check("at the start of a sentence", HomeWords.startingSentence("Washing machine", type: .appliance, kind: "washer"), "The washing machine")
        check("more about the washing machine", HomeWords.moreAbout("Washing machine", type: .appliance, kind: "washer"), "More about the washing machine")

        // The tray: a kind's own faces only; the rest under All faces.
        let trayFaces = [Face(id: "animal-01", kind: "animal", file: "", label: "A brown-and-white spaniel", group: nil, order: nil),
                         Face(id: "animal-02", kind: "animal", file: "", label: "A tabby cat", group: nil, order: nil),
                         Face(id: "person-01", kind: "person", file: "", label: "x", group: "grown-ups", order: nil),
                         Face(id: "person-02", kind: "person", file: "", label: "y", group: "children", order: nil)]
        check("a dog is offered dogs", FaceTrayOrder.own(for: .animal, kind: "dog", all: trayFaces).map(\.id), ["animal-01"])
        check("a cat is offered cats", FaceTrayOrder.own(for: .animal, kind: "cat", all: trayFaces).map(\.id), ["animal-02"])
        check("a pet of no said kind, every animal", FaceTrayOrder.own(for: .animal, kind: nil, all: trayFaces).count, 2)
        check("a grown-up, grown-ups", FaceTrayOrder.own(for: .person, kind: "adult", all: trayFaces).map(\.id), ["person-01"])
        check("a child, children", FaceTrayOrder.own(for: .person, kind: "child", all: trayFaces).map(\.id), ["person-02"])
        check("your own letter", FaceTrayOrder.letterCaption(isSelf: true), "Your letter")
        check("someone else's letter", FaceTrayOrder.letterCaption(isSelf: false), "Their letter")

        // A contact row's tap.
        check("a number calls", HomeContact.url("phone", "(312) 555-0142")?.absoluteString, "tel:3125550142")
        check("an email writes", HomeContact.url("email", "vet@example.com")?.absoluteString, "mailto:vet@example.com")
        check("a website opens", HomeContact.url("website", "pawsandclaws.example")?.absoluteString, "https://pawsandclaws.example")
        check("an address opens Maps", HomeContact.url("address", "1 Main St")?.absoluteString, "maps://?q=1%20Main%20St")
        check("no digits, nothing to call", HomeContact.url("phone", "ask at the desk") == nil, true)
        check("can't open: the small menu", HomeContact.needsMenu(opened: false), true)
        check("opened: no menu", HomeContact.needsMenu(opened: true), false)
        check("a phone's glyph", HomeContact.symbol("phone"), "phone.fill")
        let inspection = HomeDetailEdit(target: .detail("inspection_due"), label: "Inspection due", control: .day, current: .day(today))
        check("a date nothing acts on offers a to-do", HomeDetails.nothingActsOn(inspection), true)
        let birthday = HomeDetailEdit(target: .detail("birthday"), label: "Birthday", control: .birthday, current: .partial(PartialDate("--03-03")!))
        check("a birthday doesn't", HomeDetails.nothingActsOn(birthday), false)


        // Order of reasons, fallback name, provider order and removal note.
        let car = [Choice(id: "sold", label: "Sold"), Choice(id: "given_away", label: "Given away"), Choice(id: "replaced", label: "Replaced"), Choice(id: "stopped_using", label: "Stopped using it")]
        let appliance = [Choice(id: "replaced", label: "Replaced"), Choice(id: "sold", label: "Sold"), Choice(id: "given_away", label: "Given away"), Choice(id: "stopped_using", label: "Stopped using it")]
        check("a car's reasons", HomeGoneReasons.ordered(car).map(\.id), ["sold", "given_away", "replaced", "stopped_using"])
        check("an appliance's in the same places", HomeGoneReasons.ordered(appliance).map(\.id), ["sold", "given_away", "replaced", "stopped_using"])
        check("a reason the order doesn't know goes last", HomeGoneReasons.ordered([Choice(id: "lost", label: "Lost"), Choice(id: "sold", label: "Sold")]).map(\.id), ["sold", "lost"])
        check("the gone note names it", HomeGoneReasons.movedNote("The Subaru"), "The Subaru moved to No longer here.")
        // Delete… for something added by mistake.
        let furnacePage = EntityPage(id: "f", entityType: .appliance, name: "The furnace", picture: nil, left: nil, columns: [], typed: [], typedUnfilled: [],
                                 free: [], otherNames: [], providers: [], looksAfter: [], notes: [], todos: [], events: [])
        check("Delete's button", HomeDeleting.button(furnacePage), "Delete the furnace…")
        check("Delete's question", HomeDeleting.question(furnacePage), "Delete the furnace?")
        check("what deleting means", HomeDeleting.why(.appliance), "It was added by mistake, so it goes from every phone, with its to-dos and what links to it.")
        check("the deleted note", HomeDeleting.deletedNote(furnacePage), "The furnace was deleted.")
        check("a thing can be deleted", HomeDeleting.offered(type: .appliance, childsDevice: false, isMe: false, hasPhone: nil), true)
        check("not from a child's phone", HomeDeleting.offered(type: .appliance, childsDevice: true, isMe: false, hasPhone: nil), false)
        check("someone with no phone can be", HomeDeleting.offered(type: .person, childsDevice: false, isMe: false, hasPhone: false), true)
        check("not someone with a phone", HomeDeleting.offered(type: .person, childsDevice: false, isMe: false, hasPhone: true), false)
        check("not while that isn't known", HomeDeleting.offered(type: .person, childsDevice: false, isMe: false, hasPhone: nil), false)
        check("not the one deleting", HomeDeleting.offered(type: .person, childsDevice: false, isMe: true, hasPhone: false), false)
        check("the dishwasher from its kind", HomeAdding.nameFromKind(.somethingAtHome, "dishwasher"), "The dishwasher")
        check("a car from its kind", HomeAdding.nameFromKind(.carOrBike, "car"), "The car")
        check("someone isn't named by a kind", HomeAdding.nameFromKind(.someone, "adult"), nil as String?)
        check("something else names nothing", HomeAdding.nameFromKind(.somethingAtHome, "other"), nil as String?)
        check("Add the dishwasher", HomeWords.addButton("The dishwasher"), "Add the dishwasher")
        check("what a grey Add needs", HomeAdding.stillNeeded(.somethingAtHome), "Type a name, or tap what it is.")
        let mixed = [Found(id: "d", name: "Veterans Day", matched: "vet", entityType: .person, kind: nil, gone: false, score: 60),
                     Found(id: "p", name: "Paws & Claws", matched: "vet", entityType: .provider, kind: "vet", gone: false, score: 50)]
        check("saved results keep relevance order", AddSearch.results("vet", found: mixed).prefix(2).map(\.action), [.open("d"), .open("p")])


        // Child access, sentence spacing, month and year menus.
        check("a child's device can't change a role", HomeChildRules.mayChange("role", of: .person, childsDevice: true), false)
        check("nor who lives here", HomeChildRules.mayChange("lives_here", of: .person, childsDevice: true), false)
        check("but a birthday it can", HomeChildRules.mayChange("birthday", of: .person, childsDevice: true), true)
        check("a grown-up's can change a role", HomeChildRules.mayChange("role", of: .person, childsDevice: false), true)
        check("no Moving out on a child's device", HomeChildRules.mayLeave(.person, childsDevice: true), false)
        check("a car can still go", HomeChildRules.mayLeave(.vehicle, childsDevice: true), true)
        let split = HomeQuestions.splitAt("Dr Okafor at Fernhill Vets")
        check("the name before at", split?.name, "Dr Okafor")
        check("the place after", split?.place, "Fernhill Vets")
        check("the offer", split.map(HomeQuestions.splitOffer), "Dr Okafor, at Fernhill Vets?")
        check("no at, no offer", HomeQuestions.splitAt("Paws & Claws") == nil, true)
        check("at inside a word isn't one", HomeQuestions.splitAt("Batman Vets") == nil, true)
        check("nothing after at", HomeQuestions.splitAt("Dr Okafor at ") == nil, true)
        let zone = TimeZone(identifier: "America/Chicago")!
        let jan31 = Day(year: 2027, month: 1, day: 31)!.start(in: zone)
        check("to February keeps within it", Day(HomeMonthYear.set(jan31, month: 2, in: zone), in: zone), Day(year: 2027, month: 2, day: 28)!)
        check("a year ahead", Day(HomeMonthYear.set(Day(year: 2026, month: 1, day: 15)!.start(in: zone), year: 2027, in: zone), in: zone), Day(year: 2027, month: 1, day: 15)!)


        // The design audit: what an answer filed, whole portraits, the lit window inside the house.
        let vetQ = GuidedQuestion(id: "vet", ask: "Who's your vet?", answer: "provider", no: nil, hint: nil,
                                  choices: [], job: "vet", subjects: [WhomChoice(id: "p", name: "Pepper")])
        let whose = HomeQuestions.forWhom(vetQ, chosen: ["p"])
        check("the filed line", HomeQuestions.filedLine("Elm Street Vets", vetQ, whose: whose), "Elm Street Vets, Pepper's vet")
        check("the note", HomeQuestions.filedNote("Elm Street Vets", vetQ, whose: whose), "Elm Street Vets is Pepper's vet.")
        let netQ = GuidedQuestion(id: "internet", ask: "Who's your internet with?", answer: "provider", no: nil, hint: nil, choices: [])
        check("the household's internet", HomeQuestions.filedNote("Comcast", netQ, whose: HomeQuestions.forWhom(netQ, chosen: [])), "Comcast is the household's internet.")
        check("four whole portraits across an iPhone 17", PortraitRow<EmptyView>.across(width: 402), 4)
        for p in Painting.allCases {
            let w = p.litWindow
            check("\(p) window inside the house", (0.6...0.85).contains(w.x) && (0.55...0.75).contains(w.y), true)
        }

        // Coming up.
        let groom = DueTodo(id: "t", title: "Book Biscuit's grooming", who: nil, due: today.adding(days: 1), target: false, weekOf: nil, showsFrom: nil,
                            showing: true, overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
        let stamps = DueTodo(id: "s", title: "Buy stamps", who: nil, due: nil, target: false, weekOf: nil, showsFrom: nil, showing: true, overdue: false,
                             done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
        let visit = Occurrence(event: "e", title: "Grooming", day: today.adding(days: 1), starts: .at(WallTime(day: today.adding(days: 1), hour: 10, minute: 0)!),
                               ends: nil, allDay: false, timeZone: nil, place: nil, originalStart: nil)
        check("soonest first, an event before a to-do", HomeComing.items(events: [visit], todos: [stamps, groom]).map(\.id), ["e:e2026-11-25", "t:t", "t:s"])
        check("an event's when", HomeComing.when(visit, today: today), "Tomorrow, 10 am")

        // Search.
        let f = Found(id: "1", name: "Biscuit", matched: "the dog", entityType: .animal, kind: "dog", gone: false, score: 90)
        check("search says what matched", HomeSearch.line(f, kindLabel: "Dog"), "The dog")
        check("search's to-dos", HomeSearch.matching([groom, stamps], "groom").map(\.id), ["t"])
        return out
    }

    private static func page(_ type: EntityType, columns: [(String, CoreValue, String?)], left: Left? = nil) -> EntityPage {
        EntityPage(id: "x", entityType: type, name: "X", picture: nil, left: left,
                   columns: columns.map { ShownDetail(id: $0.0, label: $0.0, value: $0.1, valueLabel: $0.2) },
                   typed: [], typedUnfilled: [], free: [], otherNames: [], providers: [], looksAfter: [], notes: [], todos: [], events: [])
    }

    private static func job(_ name: String, _ job: String, other: RowID?) -> Job {
        Job(id: UUID().uuidString, other: other, otherName: name, job: job, jobLabel: HomeWords.capitalisedFirst(job))
    }
}

final class PhotoThumbnailTests: XCTestCase {
    /// A photo is drawn once at the size it's shown (its shorter side that many pixels) and kept for the next row.
    func testAPhotoIsDrawnAtItsShownSizeAndKept() {
        let done = expectation(description: "drawn")
        Task { @MainActor in
            await Self.checkPhotoThumbnail()
            done.fulfill()
        }
        wait(for: [done], timeout: 10)
    }

    @MainActor
    private static func checkPhotoThumbnail() async {
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let big = UIGraphicsImageRenderer(size: CGSize(width: 1024, height: 768), format: format).image { ctx in
            UIColor.orange.setFill(); ctx.fill(CGRect(x: 0, y: 0, width: 1024, height: 768))
        }
        let id = String(repeating: "a", count: 32)
        XCTAssertNil(PhotoThumbnails.cached(id, version: 7, pixels: 192))
        let small = await PhotoThumbnails.make(big, id, version: 7, pixels: 192)
        XCTAssertEqual(min(small.size.width * small.scale, small.size.height * small.scale), 192, accuracy: 1)
        XCTAssertNotNil(PhotoThumbnails.cached(id, version: 7, pixels: 192))
    }
}

/// Core's wording keeps its date formatters: the words are the same as a formatter made afresh each time, whatever
/// the phone's time zone, and the same formatter is reused for the same template.
final class WordingFormatterTests: XCTestCase {
    private static func afresh(_ day: Day, _ template: String) -> String {
        let f = DateFormatter()
        f.setLocalizedDateFormatFromTemplate(template)
        f.timeZone = .gmt
        return f.string(from: day.start(in: .gmt))
    }

    func testTheSameWordsAsBeforeInThreeZones() {
        let saved = NSTimeZone.default
        defer { NSTimeZone.default = saved }
        let days = [Day(year: 2026, month: 11, day: 26)!, Day(year: 2027, month: 1, day: 1)!, Day(year: 2028, month: 2, day: 29)!]
        for zone in ["America/Chicago", "Asia/Tokyo", "Pacific/Kiritimati"] {
            NSTimeZone.default = TimeZone(identifier: zone)!
            for day in days {
                XCTAssertEqual(Wording.longDay(day), Self.afresh(day, "EEEEMMMMd"), zone)
                XCTAssertEqual(Wording.weekday(day), Self.afresh(day, "EEEE"), zone)
                XCTAssertEqual(Wording.monthDay(day), Self.afresh(day, "MMMMd"), zone)
            }
        }
        XCTAssertEqual(Wording.longDay(days[0]), "Thursday, November 26")
    }

    func testAFormatterIsMadeOnce() {
        XCTAssertTrue(Formatters.shared.formatter("MMMMd", zone: .gmt) === Formatters.shared.formatter("MMMMd", zone: .gmt))
        XCTAssertFalse(Formatters.shared.formatter("MMMMd", zone: .gmt) === Formatters.shared.formatter("MMMMd", zone: TimeZone(identifier: "Asia/Tokyo")!))
    }
}

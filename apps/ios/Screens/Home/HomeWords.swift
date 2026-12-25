import Foundation

// Home's own ways of saying things, in docs/app.md's words (sections 14 to 18): a page's summary line ("Beagle,
// born June 2022"), a row's second line ("2019 Honda CR-V", "Carrier, in the basement", "Biscuit's vet and
// groomer"), dates that may lack a year or a day, a masked account ("••••4471"), and the taps and placeholders of
// adding. Plain functions over the core's models, so the checks in HomeLogicTests.swift can run them without a screen.

enum HomeWords {
    /// A row's second line, from its own fields, else its kind.
    static func recordLine(_ e: EntitySummary) -> String? {
        let kind = e.kindLabel.map { HomeWords.word(e.kind, label: $0) }
        switch e.entityType {
        case .vehicle?:
            return HomeWords.vehicleLine(year: e.year.map(String.init), make: e.make, model: e.model) ?? kind
        case .appliance?:
            return HomeWords.applianceLine(make: e.make, location: e.location, kind: e.kind == "other" ? nil : kind)
        case .provider?:
            let jobs = HomeWords.providerLine(e.jobs ?? [], does: kind)
            guard let focus = e.providerFocus else { return jobs }
            if e.jobs?.isEmpty != false { return focus.label }
            return [focus.label, jobs].compactMap { $0 }.joined(separator: " · ")
        case .animal?:
            return HomeWords.joinedSentence([e.breed ?? kind])
        case .person?:
            return e.kind.map(HomeWords.roleWord)
        case nil:
            return kind
        }
    }
    // MARK: Dates

    /// A date that may lack its year or day: "March 3", "May 9, 2018", "June 2022", "2019".
    static func partialDate(_ d: PartialDate) -> String {
        switch (d.year, d.month, d.day) {
        case let (y?, m?, day?): "\(monthName(m)) \(day), \(y)"
        case let (nil, m?, day?): "\(monthName(m)) \(day)"
        case let (y?, m?, nil): "\(monthName(m)) \(y)"
        case let (y?, nil, nil): "\(y)"
        default: ""
        }
    }

    /// A whole day with its year: "March 31, 2027".
    static func fullDay(_ d: Day) -> String { "\(monthName(d.month)) \(d.day), \(d.year)" }

    /// A note's date: "October 3", with the year only when it isn't this year's.
    static func noteDay(_ d: Day, today: Day) -> String {
        d.year == today.year ? "\(monthName(d.month)) \(d.day)" : fullDay(d)
    }

    /// January … December, in English as the design writes them.
    static func monthName(_ m: Int) -> String {
        let names = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
        return (1...12).contains(m) ? names[m - 1] : ""
    }

    /// A length as a detail shows it: "Every 3 months", "Every week".
    static func length(_ l: Length) -> String {
        let unit: String
        switch l.unit {
        case .days: unit = l.count == 1 ? "day" : "days"
        case .weeks: unit = l.count == 1 ? "week" : "weeks"
        case .months: unit = l.count == 1 ? "month" : "months"
        case .years: unit = l.count == 1 ? "year" : "years"
        }
        return l.count == 1 ? "Every \(unit)" : "Every \(l.count) \(unit)"
    }

    // MARK: Values

    /// A detail's value as a page shows it, or nil when nobody has said.
    static func value(_ d: ShownDetail) -> String? {
        if d.id == "account" {
            guard let text = d.value.text, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
            return masked(text)
        }
        if let label = d.valueLabel, !label.isEmpty { return word(d.value.text, label: label) }
        switch d.value {
        case .null: return nil
        case .bool(let b): return b ? "Yes" : "No"
        case .number(let n): return String(n)
        case .text(let s):
            let t = s.trimmingCharacters(in: .whitespacesAndNewlines)
            if t.isEmpty { return nil }
            if d.id == "installed_between" { return ApplianceAge.words(t) ?? t }
            if let control = HomeDetailControl.of(d), control.isDate {
                if let day = Day(t), control == .day { return fullDay(day) }
                if let p = PartialDate(t) { return partialDate(p) }
            }
            if HomeDetailControl.of(d) == .length, let l = Length(t) { return length(l) }
            return t
        }
    }

    /// A stored word's label, with "other" said as the design says it.
    static func word(_ id: String?, label: String) -> String {
        id == "other" ? "Something else" : label
    }

    /// An account number shown masked: "••••4471". Four or fewer characters are hidden wholly.
    static func masked(_ account: String) -> String {
        let chars = Array(account.filter { !$0.isWhitespace })
        guard chars.count > 4 else { return "••••" }
        return "••••" + String(chars.suffix(4))
    }

    // MARK: A page's summary, a row's second line

    /// The text of a column by id, if set.
    static func text(_ page: EntityPage, _ id: String) -> String? {
        let all = page.columns + page.typed
        guard let d = all.first(where: { $0.id == id }) else { return nil }
        switch d.value {
        case .text(let s): return s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : s
        case .number(let n): return String(n)
        default: return nil
        }
    }

    /// A column's label for a word ("Dog", "Vet"), with "other" said as "Something else".
    static func wordLabel(_ page: EntityPage, _ id: String) -> String? {
        guard let d = page.columns.first(where: { $0.id == id }), let label = d.valueLabel, !label.isEmpty else { return nil }
        return word(d.value.text, label: label)
    }

    /// "Grown-up", "Child".
    static func roleWord(_ role: String) -> String {
        switch role {
        case "adult": "Grown-up"
        case "child": "Child"
        default: "Someone"
        }
    }

    /// "No longer here since October 3, 2026. Sold."
    static func goneLine(_ left: Left) -> String {
        var s = "No longer here"
        if let on = left.on.flatMap(PartialDate.init) { s += " since \(partialDate(on))" }
        s += "."
        if let why = reason(left) { s += " \(why)." }
        return s
    }

    /// Why it left, in the core's words when it's one of the reasons offered ("Sold"), else as typed; nothing
    /// for "other" or a blank.
    static func reason(_ left: Left) -> String? {
        if let label = left.whyLabel, !label.isEmpty, left.why != "other" { return label }
        guard let why = left.why?.trimmingCharacters(in: .whitespaces), !why.isEmpty, why != "other" else { return nil }
        return why
    }

    /// Who set a detail: "Set by Jo on November 3", "From the calendar"; nil when there's nothing to say.
    static func setBy(_ s: SetBy, today: Day) -> String? {
        switch s.how {
        case "person":
            guard let name = s.by?.name, !name.isEmpty else { return nil }
            return s.on.map { "Set by \(name) on \(noteDay($0, today: today))" } ?? "Set by \(name)"
        case "calendar": return "From the calendar"
        default: return nil
        }
    }

    /// "2019 Honda CR-V"; nil when none is known.
    static func vehicleLine(year: String?, make: String?, model: String?) -> String? {
        let parts = [year, make, model].compactMap { $0?.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        return parts.isEmpty ? nil : parts.joined(separator: " ")
    }

    /// "in the basement" from "basement"; "in Jo's room" from "Jo's room"; a place that already says where
    /// ("under the stairs") is kept.
    static func whereItIs(_ location: String) -> String {
        let t = location.trimmingCharacters(in: .whitespaces)
        let lower = t.lowercased()
        let says = ["in ", "on ", "at ", "under ", "by ", "behind ", "beside ", "next to ", "outside", "upstairs", "downstairs", "above ", "below "]
        if says.contains(where: { lower.hasPrefix($0) }) { return t }
        if lower.hasPrefix("the ") { return "in " + inSentence(t) }
        // Someone's room needs no "the".
        let first = t.split(separator: " ").first.map(String.init) ?? t
        if isPossessive(first) { return "in \(t)" }
        return "in the " + lowerFirst(t)
    }

    /// Whether a word is a possessive: "Jo's", "Jo’s", "the Riveras'".
    static func isPossessive(_ word: String) -> Bool {
        let w = word.replacingOccurrences(of: "’", with: "'")
        return w.hasSuffix("'s") || w.hasSuffix("s'")
    }

    /// The first letter in lower case, unless the word is all capitals ("HVAC closet" stays).
    static func lowerFirst(_ s: String) -> String {
        let first = s.split(separator: " ").first.map(String.init) ?? s
        if first.count > 1, first == first.uppercased() { return s }
        guard let f = s.first else { return s }
        return f.lowercased() + s.dropFirst()
    }

    /// A name inside a sentence: "The furnace" reads "the furnace" after a word ("Who looks after the furnace");
    /// a name with no article is kept ("Biscuit").
    static func inSentence(_ name: String) -> String {
        name.hasPrefix("The ") ? "the" + name.dropFirst(3) : name
    }

    /// A thing's name inside a sentence: a car or something at home named by what it is gets "the" ("Who looks
    /// after the washing machine", "the Skoda"); one that starts with "The" keeps it, lower case ("the furnace");
    /// someone's name, a pet's or a company's is kept as it is ("Biscuit", "Paws & Claws").
    static func inSentence(_ name: String, type: EntityType?, kind: String?) -> String {
        let t = name.trimmingCharacters(in: .whitespaces)
        if t.hasPrefix("The ") || t.hasPrefix("the ") { return inSentence(t) }
        guard type == .vehicle || type == .appliance else { return t }
        let first = t.split(separator: " ").first.map(String.init) ?? t
        let lower = first.lowercased()
        if ["a", "an", "my", "our", "your"].contains(lower) || isPossessive(first) { return t }
        // Named by its kind ("Washing machine", "Fridge"): a common noun, so lower case after "the".
        let kindWords = [kind?.replacingOccurrences(of: "_", with: " "), type.flatMap { kindTap($0, kind) }].compactMap { $0?.lowercased() }
        let common = kindWords.contains(t.lowercased()) || commonThings.contains(t.lowercased())
        return "the " + (common ? lowerFirst(t) : t)
    }

    /// A page's name inside a sentence.
    static func inSentence(_ page: EntityPage) -> String {
        inSentence(page.name, type: page.entityType, kind: text(page, kindColumn(page.entityType)))
    }

    /// The same at the start of a sentence: "The washing machine is no longer here".
    static func startingSentence(_ name: String, type: EntityType?, kind: String?) -> String {
        capitalisedFirst(inSentence(name, type: type, kind: kind))
    }

    /// Things named by what they are, beyond the core's kinds: "Washing machine" is a washer.
    static let commonThings: Set<String> = [
        "washing machine", "tumble dryer", "freezer", "fridge freezer", "boiler", "heat pump", "microwave", "car", "bike",
        "van", "boat", "trailer", "motorbike", "scooter", "lawn mower", "lawnmower", "dehumidifier", "kettle",
    ]

    /// The possessive of a name: "Biscuit's", "the Riveras'", "Jo's bike's".
    static func possessive(_ name: String) -> String {
        let t = name.trimmingCharacters(in: .whitespaces)
        return t.hasSuffix("s") ? t + "'" : t + "'s"
    }

    /// Whether two names are the same words, punctuation and case aside ("Paws and Claws", "Paws & Claws").
    static func sameWords(_ a: String, _ b: String) -> Bool {
        func words(_ s: String) -> [String] {
            s.lowercased().replacingOccurrences(of: "&", with: "and").split { !$0.isLetter && !$0.isNumber }.map(String.init)
        }
        return words(a) == words(b)
    }

    /// An appliance's second line on Home: "Carrier, in the basement".
    static func applianceLine(make: String?, location: String?, kind: String?) -> String? {
        let parts = [make?.trimmingCharacters(in: .whitespaces), location.map(whereItIs)].compactMap { $0 }.filter { !$0.isEmpty }
        return parts.isEmpty ? kind : parts.joined(separator: ", ")
    }

    /// A provider's second line on Home, saying for whom: "Biscuit's vet and groomer", "Internet", "Eli and Nora's
    /// dentist". With nobody yet, its line of work.
    static func providerLine(_ looksAfter: [Job], does: String?) -> String? {
        // Each one looked after, with its jobs, in the page's order.
        var byWhom: [(name: String, household: Bool, jobs: [String])] = []
        for j in looksAfter {
            guard let job = j.jobLabel ?? j.job else { continue }
            let household = j.other == nil
            if let i = byWhom.firstIndex(where: { $0.name == j.otherName && $0.household == household }) {
                if !byWhom[i].jobs.contains(job) { byWhom[i].jobs.append(job) }
            } else {
                byWhom.append((j.otherName, household, [job]))
            }
        }
        guard !byWhom.isEmpty else { return does }
        for i in byWhom.indices { byWhom[i].jobs.sort { jobOrder($0) < jobOrder($1) } }
        // Those with the same jobs said together: "Eli and Nora's dentist".
        var groups: [(names: [String], household: Bool, jobs: [String])] = []
        for w in byWhom {
            if let i = groups.firstIndex(where: { $0.jobs == w.jobs && $0.household == w.household && !w.household }) {
                groups[i].names.append(w.name)
            } else {
                groups.append(([w.name], w.household, w.jobs))
            }
        }
        let parts = groups.map { g -> String in
            // "Something else" isn't a job to put after a name: "For Biscuit", or "vet" alone beside a real job.
            let real = g.jobs.filter { !isOther($0) }
            let names = list(g.names.map(inSentence))
            if real.isEmpty { return g.household ? "for the whole household" : "for \(names)" }
            let jobs = list(real.map { $0.lowercased() })
            return g.household ? jobs : "\(possessive(names)) \(jobs)"
        }
        return capitalisedFirst(parts.joined(separator: ", "))
    }

    /// Whether a job is "other" (stored or as its label).
    static func isOther(_ job: String) -> Bool {
        let j = job.lowercased()
        return j == "other" || j == "something else"
    }

    /// On someone's page, one row per provider with what for: ("Paws & Claws", "Vet and groomer").
    static func jobRows(_ jobs: [Job]) -> [(id: RowID?, name: String, line: String, uses: [RowID])] {
        var rows: [(id: RowID?, name: String, line: String, uses: [RowID])] = []
        var jobsFor: [[String]] = []
        for j in jobs {
            let job = (j.jobLabel ?? j.job ?? "").lowercased()
            if let i = rows.firstIndex(where: { $0.id == j.other && $0.name == j.otherName }) {
                if !job.isEmpty, !jobsFor[i].contains(job) { jobsFor[i].append(job) }
                rows[i].uses.append(j.id)
            } else {
                rows.append((j.other, j.otherName, "", [j.id]))
                jobsFor.append(job.isEmpty ? [] : [job])
            }
        }
        for i in rows.indices { rows[i].line = capitalisedFirst(list(jobsFor[i].sorted { jobOrder($0) < jobOrder($1) })) }
        return rows
    }

    /// Each action removes exactly one uses row, even when the display groups several roles.
    static func unlinkLabel(_ job: Job) -> String {
        guard let name = job.jobLabel ?? job.job, !name.isEmpty else { return "Remove link" }
        return "Remove \(name.lowercased()) link"
    }

    static func linkLine(_ roles: String, other: EntitySummary?, fromProvider: Bool) -> String {
        if fromProvider, let other, other.entityType == .vehicle || other.entityType == .appliance,
           let context = recordLine(other) {
            return roles.isEmpty ? context : roles + " · " + context
        }
        if !fromProvider, let type = other?.providerFocus?.label {
            return roles.isEmpty ? type : roles + " · " + type
        }
        return roles
    }

    /// A job's place in the taps' order, so Paws & Claws reads "vet and groomer".
    static func jobOrder(_ job: String) -> Int {
        helperTaps.firstIndex { $0.label.lowercased() == job.lowercased() || $0.id == job.lowercased() } ?? helperTaps.count
    }

    /// "Biscuit, vet and groomer": a provider's Looks after row.
    static func looksAfterLine(name: String, jobs: String) -> String {
        jobs.isEmpty ? name : "\(name), \(jobs.lowercased())"
    }

    /// "a and b", "a, b and c" (the design's lists have no serial comma).
    static func list(_ items: [String]) -> String {
        switch items.count {
        case 0: ""
        case 1: items[0]
        default: items.dropLast().joined(separator: ", ") + " and " + items[items.count - 1]
        }
    }

    static func capitalisedFirst(_ s: String) -> String {
        guard let f = s.first else { return s }
        return f.uppercased() + s.dropFirst()
    }

    /// Parts joined as one sentence with commas, the first capitalised: "Beagle, born June 2022".
    static func joinedSentence(_ parts: [String?]) -> String? {
        let p = parts.compactMap { $0 }.filter { !$0.isEmpty }
        return p.isEmpty ? nil : capitalisedFirst(p.joined(separator: ", "))
    }

    // MARK: Adding

    /// "Also called"'s placeholder, for the kind of thing it is: "the dog", "the dentist", "the car".
    static func otherNamePlaceholder(_ type: EntityType, kind: String?) -> String {
        switch type {
        case .person: "A nickname"
        case .animal: kind.flatMap { $0 == "other" ? nil : "the \($0)" } ?? "the pet"
        case .vehicle: kind.flatMap { $0 == "other" ? nil : "the \($0)" } ?? "the car"
        case .appliance, .provider:
            kind.flatMap { $0 == "other" ? nil : "the " + $0.replacingOccurrences(of: "_", with: " ") } ?? (type == .provider ? "the vet" : "the fridge")
        }
    }

    /// What someone or something is, as a picker's second line: "Grown-up", "Child", "Dog".
    static func whatItIs(_ type: EntityType, _ e: EntitySummary) -> String? {
        if type == .person { return e.kind.map(roleWord) }
        return e.kindLabel.map { word(e.kind, label: $0) }
    }

    /// The sun button of adding, named for what's typed: "Add Biscuit", or "Add it" for a long name.
    static func addButton(_ name: String) -> String {
        let t = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if t.isEmpty { return "Add" }
        return t.count > 16 ? "Add it" : "Add \(inSentence(t))"
    }

    /// "More about Biscuit", "More about the Honda"; with a long or empty name, "More about them" for someone
    /// and "More about it" for anything else.
    static func moreAbout(_ name: String, person: Bool = false, type: EntityType? = nil, kind: String? = nil) -> String {
        let t = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if t.isEmpty || t.count > 16 { return person ? "More about them" : "More about it" }
        return "More about " + inSentence(t, type: type, kind: kind)
    }

    /// The sheet's title for what's added.
    static func addTitle(_ adding: HomeAddition) -> String {
        switch adding {
        // "New pet" is the design's; the rest are the words Home's own lists and menu use.
        case .someone: "New person"
        case .pet: "New pet"
        case .carOrBike: "New car or bike"
        case .somethingAtHome: "Something at home"
        case .someoneWhoHelps: "Someone who helps"
        }
    }

    /// The name's placeholder by kind: "Biscuit", "The Honda", "The fridge", "Paws & Claws", "Gran".
    static func namePlaceholder(_ adding: HomeAddition) -> String {
        switch adding {
        case .someone: "Gran"
        case .pet: "Biscuit"
        case .carOrBike: "The Honda"
        case .somethingAtHome: "The fridge"
        case .someoneWhoHelps: "Paws & Claws"
        }
    }

    /// "What kind", as taps, in the design's words: (stored word, what the tap says).
    static func kindTaps(_ adding: HomeAddition) -> [(id: String, label: String)] {
        switch adding {
        case .someone: [("adult", "A grown-up"), ("child", "A child")]
        case .pet: [("dog", "Dog"), ("cat", "Cat"), ("bird", "Bird"), ("fish", "Fish"), ("rabbit", "Rabbit"), ("other", "Something else")]
        case .carOrBike:
            [("car", "Car"), ("motorcycle", "Motorcycle"), ("bicycle", "Bicycle"), ("boat", "Boat"), ("trailer", "Trailer"), ("other", "Something else")]
        case .somethingAtHome:
            [("furnace", "Furnace"), ("air_conditioner", "Air conditioner"), ("water_heater", "Water heater"), ("fridge", "Fridge"),
             ("dishwasher", "Dishwasher"), ("oven", "Oven"), ("washer", "Washer"), ("dryer", "Dryer"), ("smoke_alarm", "Smoke alarm"),
             ("solar_panels", "Solar panels"), ("inverter", "Inverter"), ("home_battery", "Home battery"),
             ("other", "Something else")]
        case .someoneWhoHelps: helperTaps
        }
    }

    /// "Someone who helps", and "What for?" in Who looks after what.
    static let helperTaps: [(id: String, label: String)] = [
        ("vet", "Vet"), ("groomer", "Groomer"), ("doctor", "Doctor"), ("dentist", "Dentist"), ("school", "School"), ("childcare", "Childcare"),
        ("insurer", "Insurer"), ("internet", "Internet"), ("electricity", "Electricity"), ("gas", "Gas"), ("water", "Water"), ("phone", "Phone"),
        ("landscaping", "Landscaping"), ("cleaning", "Cleaning"), ("mechanic", "Mechanic"), ("plumber", "Plumber"),
        ("electrician", "Electrician"), ("handyman", "Handyman"), ("heating_and_cooling", "Heating and cooling"), ("other", "Something else"),
    ]

    /// The kind's word as the design's taps say it, for a type: "Dog", "Air conditioner", "A grown-up".
    static func kindTap(_ type: EntityType, _ id: String?) -> String? {
        guard let id else { return nil }
        let adding: HomeAddition = switch type {
        case .person: .someone
        case .animal: .pet
        case .vehicle: .carOrBike
        case .appliance: .somethingAtHome
        case .provider: .someoneWhoHelps
        }
        return kindTaps(adding).first { $0.id == id }?.label
    }

    /// The column that holds a type's kind ("kind", "role", "does").
    static func kindColumn(_ type: EntityType) -> String {
        switch type {
        case .person: "role"
        case .provider: "does"
        default: "kind"
        }
    }

    /// The painted vehicle that matches a kind of vehicle, if one does: the small car for a car.
    static func vehicleFace(_ kind: String?) -> String? {
        switch kind {
        case "car": "thing-vehicle-car"
        case "motorcycle": "thing-vehicle-motorbike"
        case "bicycle": "vehicle-bike"
        default: nil
        }
    }
}

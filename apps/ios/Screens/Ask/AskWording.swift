import Foundation
import Speech

// Ask's words (docs/app.md section 19), made from what the core returns: the chips under "What it looked at",
// the line while it works ("Looking at Biscuit's page…"), the download's progress ("540 MB of 1.3 GB"), the three
// questions an empty chat offers, and each failure's line. AskWordingTests.swift checks them.

enum AskWording {
    /// "Biscuit's", "Paws & Claws'": a name's possessive, as the design writes "Biscuit's page".
    static func possessive(_ name: String) -> String {
        name.hasSuffix("s") ? "\(name)'" : "\(name)'s"
    }

    /// A chip's words: what a lookup looked at. "Biscuit's page", "To-dos about Biscuit", "November 28 to 29".
    static func chip(_ l: LookedUp, today: Day) -> String {
        let subject = l.name ?? l.asked
        switch l.lookup {
        case "entity_page":
            return subject.map { "\(possessive($0)) page" } ?? "A page"
        case "find_entity":
            return l.name ?? l.asked.map { "Looking for \($0)" } ?? "Your home"
        case "events_between", "whats_on":
            let days = span(l.from, l.to, today: today) ?? l.asked ?? "The calendar"
            // "Today" and "Tomorrow" go lower-case mid-phrase; a month keeps its capital.
            let mid = (days == "Today" || days == "Tomorrow") ? days.lowercasedFirst : days
            return l.name.map { "\(possessive($0)) events, \(mid)" } ?? days
        case "todos":
            return l.name.map { "To-dos about \($0)" } ?? "To-dos"
        case "last_done":
            if let m = l.matched, let title = m.components(separatedBy: " → ").last, title != m, title != "nothing" { return title }
            return l.asked.map { "When \($0) was done" } ?? "When it was done"
        case "history":
            return subject.map { "\(possessive($0)) history" } ?? "History"
        case "address_book":
            return "The address book"
        default:
            return "Your home"
        }
    }

    /// "What it looked at": one chip per thing that was found, the page's words winning over the name's ("Biscuit's
    /// page", not "Biscuit" and "Biscuit's page"). Lookups that found nothing aren't chips: the answer says what wasn't found, in the model's words.
    static func chips(_ lookedUp: [LookedUp], today: Day) -> [(words: String, lookup: LookedUp)] {
        var out: [(words: String, lookup: LookedUp)] = []
        var keys: [String: Int] = [:]
        // A search opens nothing: it's said in the quiet line (`searched`), not offered as a chip.
        for l in lookedUp where l.found && l.lookup != "search" {
            let words = chip(l, today: today)
            // The same thing is the same chip: its entity (unless it's someone's days), its days, or its words.
            let key = l.from.map { "days:\($0)-\(l.to?.description ?? "")-\(l.entity ?? "")" } ?? l.entity.map { "entity:\($0)" } ?? "words:\(words)"
            if let at = keys[key] {
                if l.lookup == "entity_page" { out[at] = (words, l) }
                continue
            }
            keys[key] = out.count
            out.append((words, l))
        }
        return out
    }

    /// A model's row in "Ask uses": the one recommended for this phone says so; the others say what they are.
    static func modelRow(_ m: SmallModel, recommended: Bool) -> String {
        recommended ? "Recommended for this \(PlatformDevice.word), \(m.sizeWords)" : m.line
    }

    /// An answer as shown: a Markdown list's markers ("* ", "- " at a line's start) drawn as bullets, keeping their
    /// indent. Only the marks change, never the words.
    static func shown(_ text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false).map { line -> String in
            let indent = line.prefix { $0 == " " }
            let rest = line.dropFirst(indent.count)
            for mark in ["* ", "- "] where rest.hasPrefix(mark) {
                return indent + "• " + rest.dropFirst(mark.count).drop { $0 == " " }
            }
            return String(line)
        }.joined(separator: "\n")
    }

    /// The line under the trail while it works, in plain words, never a number: a lookup under way by what it looks
    /// at ("Looking at Biscuit's page…", "Checking this weekend…"); otherwise what the model is doing ("Getting
    /// ready…", "Reading about your home…", "Thinking it over…", "Working out where to look…", "Reading what it
    /// found…"). Once words come, the words are the state, and the line goes.
    static func working(_ stage: AskStage?, running: [LookedUp], lookedUp: [LookedUp], first: Bool = false, today: Day) -> String {
        if let l = running.last { return lookingAt(l, today: today) }
        switch stage {
        case .loading?: return first ? "Waking up. The first answer takes a little longer." : "Getting ready…"
        case .reading?: return lookedUp.isEmpty ? "Reading about your home…" : "Reading what it found…"
        case .thinking?: return "Thinking it over…"
        case .writing?: return "Working out where to look…"
        case nil: return lookedUp.isEmpty ? "Thinking it over…" : "Reading what it found…"
        }
    }

    /// For testing: whether this app ever asked for speech recognition (only an older build did; SpeechAnalyzer needs
    /// the microphone alone). Reading it asks nothing.
    static func speechPermission(_ status: SFSpeechRecognizerAuthorizationStatus) -> String {
        switch status {
        case .notDetermined: "Never asked"
        case .authorized: "Asked, and allowed"
        case .denied: "Asked, and denied"
        case .restricted: "Restricted on this \(PlatformDevice.word)"
        @unknown default: "Unknown"
        }
    }

    /// Under "Ask about your home" in an empty chat.
    static let emptyLine = "Your calendars, to-dos and the family's pages. It looks things up and tells you where it looked."

    static let pageHint = "Look up a detail or describe a change in your own words."
    static let pageQuestions = ["What details have we saved?", "What’s linked to this page?", "Any upcoming events or to-dos?"]

    /// Symbols for the suggested questions in the empty chat.
    static func starterSymbol(_ q: String) -> String {
        if q == pageQuestions[0] { return "doc.text" }
        if q == pageQuestions[1] { return "link" }
        if q == pageQuestions[2] { return "calendar" }
        return q.hasPrefix("What's on") ? "calendar" : q.hasPrefix("What needs") ? "checklist" : "questionmark"
    }

    /// After this long with no words, a second line says it's still at it.
    static let stillWorkingAfter: TimeInterval = 20
    static let stillWorking = "Still working. Small models take their time."

    /// For testing ("Show Ask's working"): the model Ask uses, by name.
    static func modelName(_ choice: AskModelChoice?) -> String? {
        switch choice {
        case .onDevice(let file, let thinking)?:
            let name = SmallModel.all.first { $0.file == file }?.name ?? file
            return thinking.map { "\(name), thinking \(thinkingName($0).lowercased())" } ?? name
        case .address(_, let model)?: return model
        case nil: return nil
        }
    }

    /// What the model on this iPhone is doing, as it reports it, before any words come: loading, reading the home's
    /// details (and later what its lookups found) with how far through, thinking with how many tokens so far, or
    /// writing a lookup. Nil with nothing reported (a computer at home reports nothing until words come).
    static func doing(_ stage: AskStage?, afterLookups: Bool) -> String? {
        switch stage {
        case .loading?: return "Getting ready…"
        case .reading(let done, let total)? where total > 0:
            let percent = min(100, done * 100 / total)
            return (afterLookups ? "Reading what it found… " : "Reading your home's details… ") + "\(percent)%"
        case .reading?: return afterLookups ? "Reading what it found…" : "Reading your home's details…"
        case .thinking(let tokens)?: return tokens > 0 ? "Thinking… \(tokens) tokens" : "Thinking…"
        case .writing?: return "Choosing what to look up…"
        case nil: return nil
        }
    }

    /// Where Ask runs, as Settings names it.
    static func placeName(_ p: AskPlace) -> String {
        switch p {
        case .phone: "On this \(PlatformDevice.word)"
        case .home: "A computer at home"
        }
    }

    /// The line under each place: what it means and what leaves the phone.
    static func placeLine(_ p: AskPlace) -> String {
        switch p {
        case .phone: "A small model downloaded to this \(PlatformDevice.word). Nothing leaves it."
        case .home: "A model on your own computer, reached over your home network or a private address."
        }
    }

    /// Thinking as shipped, when nobody has chosen (the core's DEFAULT_THINKING).
    static let defaultThinking: AskThinking = .short

    /// Thinking's choices, as Settings names them.
    static func thinkingName(_ t: AskThinking) -> String {
        switch t {
        case .off: "Off"
        case .short: "Short"
        case .full: "Full"
        }
    }

    /// Waiting text for an on-device answer.
    static func thinkingLine(_ t: AskThinking) -> String {
        switch t {
        case .off: "Answers soonest, but gets more wrong."
        case .short: "Thinks briefly first. Most answers in about 10 seconds."
        case .full: "Thinks as long as it likes. Often close to a minute, and right about as often as Short."
        }
    }

    /// The line after a question was paused because the app went to the background.
    static let pausedInBackground = "Paused while Homefellow was in the background."

    /// How many of the latest answers in a chat are always shown whole.
    static let wholeAnswers = 3

    /// How many lines of an answer show before "More".
    static let shownLines = 6

    /// The address as Ask will use it: trimmed, and given `/v1` when it has no path, as the core keeps it. Nil when
    /// it isn't an http or https address yet.
    static func addressAsUsed(_ typed: String) -> String? {
        var url = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        while url.hasSuffix("/") { url.removeLast() }
        let rest: Substring
        if url.lowercased().hasPrefix("https://") { rest = url.dropFirst(8) }
        else if url.lowercased().hasPrefix("http://") { rest = url.dropFirst(7) }
        else { return nil }
        guard let host = rest.split(separator: "/").first, !host.isEmpty, !url.contains(" ") else { return nil }
        return rest.contains("/") ? url : url + "/v1"
    }

    /// The first time, in a build with no download: only what they can do.
    static let noDownloadLine = "Ask uses a computer at home. Add its address."
    /// What that means, in one plain line under it.
    static let noDownloadPlain = "That's a computer in your home running a program that answers questions. You type in where to find it, and Ask sends it your questions."

    /// Whether turning Keep Ask ready off stops the download: only one under way (or on its way, waiting).
    static func stopsOnKeepOff(_ state: DownloadState) -> Bool {
        switch state {
        case .downloading, .waitingForWiFi, .stopped: true
        default: false
        }
    }

    /// Where Ask runs, as offered: a build that can't download a model offers only A computer at home.
    static func placesOffered(downloadAvailable: Bool) -> [AskPlace] { downloadAvailable ? AskPlace.allCases : [.home] }

    /// The "How?" page, part by part.
    static func computerHelp(downloadAvailable: Bool) -> [(heading: String, text: String)] {
        var parts: [(heading: String, text: String)] = downloadAvailable ? [
            ("On this \(PlatformDevice.word)", "Ask gets a small model, about 530 MB, by itself, on Wi-Fi, as soon as your household is set up. It runs on this \(PlatformDevice.word), and nothing you ask leaves it. Answers take longer than with a computer. Settings, under Ask uses, has a larger one for \(PlatformDevice.word)s with the memory."),
        ] : []
        parts += [
            ("What kind of computer", "A Mac or PC that stays on at home, ideally with 16 GB of memory or more. A newer Mac with Apple silicon works well. It has to be on the same Wi-Fi as this \(PlatformDevice.word), or reachable over a private network you set up."),
            ("The program it needs", "A free program that runs a language model and answers questions: Ollama (ollama.com) or LM Studio (lmstudio.ai). Install one, download a model in it (Qwen3 or a newer Qwen works well), and turn on its server so other devices can reach it."),
            ("Where to find the address", "It's the computer's address on your network with the program's port: for example http://192.0.2.20:11434 for Ollama, or http://192.0.2.20:1234 for LM Studio. The computer's network settings show its address; the program's server settings show the port. Type the model's name as the program lists it."),
        ]
        if !downloadAvailable {
            parts.append(("Without a computer", "A small model that runs on this \(PlatformDevice.word) itself is coming. This version of Homefellow can't download it yet."))
        }
        return parts
    }

    /// The line while it works: "Looking at Biscuit's page…", "Looking at this weekend…". Before any lookup,
    /// "Reading your question…", while the model reads it and decides what to look up.
    static func lookingAt(_ l: LookedUp?, today: Day) -> String {
        guard let l else { return "Reading your question…" }
        if l.lookup == "events_between" || l.lookup == "whats_on", let asked = l.asked, !asked.contains("-") {
            return "Checking \(asked)…"
        }
        let words = chip(l, today: today)
        // A to-do's own title is quoted as written, never lower-cased into the sentence.
        if l.lookup == "last_done", let m = l.matched, m.contains(" → "), words != m {
            return "Looking at \u{201C}\(words)\u{201D}…"
        }
        if l.lookup == "events_between" || l.lookup == "whats_on" {
            // A month keeps its capital; "Today" and "Tomorrow" don't.
            return "Checking \(words == "Today" || words == "Tomorrow" ? words.lowercasedFirst : words)…"
        }
        return "Looking at \(words.lowercasedFirstUnlessName(l))…"
    }

    /// The days a span covers: "Today", "Tomorrow", "Saturday, November 28", "November 28 to 29", "November 30 to
    /// December 6".
    static func span(_ from: Day?, _ to: Day?, today: Day) -> String? {
        guard let from else { return nil }
        let to = to ?? from
        if from == to {
            if from == today { return "Today" }
            if from == today.adding(days: 1) { return "Tomorrow" }
            return Wording.longDay(from)
        }
        if from.month == to.month && from.year == to.year { return "\(Wording.monthDay(from)) to \(to.day)" }
        return "\(Wording.monthDay(from)) to \(Wording.monthDay(to))"
    }

    /// "540 MB of 1.3 GB", the design's way: whole megabytes below a gigabyte, one decimal above.
    static func progress(_ done: Int64, of total: Int64) -> String { "\(size(done)) of \(size(total))" }

    /// "540 MB", "1.3 GB".
    static func size(_ bytes: Int64) -> String { size(bytes, rule: .toNearestOrAwayFromZero) }

    /// A size rounded one way: up for what's needed, down for what's free, so the two never read the same.
    static func size(_ bytes: Int64, rule: FloatingPointRoundingRule) -> String {
        let mb = Double(max(bytes, 0)) / 1_000_000
        if mb.rounded(rule) < 1000 { return "\(Int(mb.rounded(rule))) MB" }
        let gb = (mb / 100).rounded(rule) / 10
        return String(format: "%.1f GB", gb)
    }

    /// "Ask needs 1.5 GB free. This iPhone has 1.4 GB.": the need rounded up and the free space down.
    /// The one quiet line while Ask isn't ready yet, with real progress and what to do: nil when there's nothing to say.
    static func readiness(state: DownloadState, wait: AskReadyWait?, keep: Bool) -> String? {
        guard keep else { return "Ask is off on this \(PlatformDevice.word). Turn on Keep Ask ready in Ask uses." }
        switch state {
        case .downloading(let done, let total): return "Getting Ask ready… " + readyProgress(done, of: total)
        case .checking: return "Getting Ask ready… checking the download"
        case .ready: return nil
        // A download started by hand and refused for room says so, as the keeper's own wait does.
        case .notEnoughSpace(let needed, let free): return "Not enough room on this \(PlatformDevice.word): free up \(size(needed - free, rule: .up)) to get Ask ready."
        case .damaged: return damaged
        default: break
        }
        switch wait {
        case .forWiFi?: return "Waiting for Wi-Fi to get Ask ready"
        case .lowDataMode?: return "Waiting for Wi-Fi without Low Data Mode to get Ask ready"
        case .room(let more)?: return "Not enough room on this \(PlatformDevice.word): free up \(size(more, rule: .up)) to get Ask ready."
        default: return "Getting Ask ready…"
        }
    }

    /// "310 of 530 MB", "0.4 of 1.3 GB": the unit said once.
    static func readyProgress(_ done: Int64, of total: Int64) -> String {
        if total < 1_000_000_000 {
            return "\(Int((Double(done) / 1_000_000).rounded(.down))) of \(Int((Double(total) / 1_000_000).rounded())) MB"
        }
        return String(format: "%.1f of %.1f GB", Double(done) / 1_000_000_000, Double(total) / 1_000_000_000)
    }

    /// Under the model's status in Ask uses.
    static let keepLine = "Ask gets the model made for this \(PlatformDevice.word) by itself, on Wi-Fi, so it's ready when you are. Turned off, nothing downloads."

    /// Where the model on this iPhone stands, in Ask uses: words only, the progress bar beside it says how far.
    static func phoneStatus(state: DownloadState, wait: AskReadyWait?, keep: Bool) -> String {
        switch state {
        case .ready: return "Ready. Your questions stay on this \(PlatformDevice.word)."
        // With how much of how much: "Downloading… 310 MB of 529 MB".
        case .downloading(let done, let total): return "Downloading… " + progress(done, of: total)
        case .checking: return "Checking the download…"
        case .damaged: return damaged
        case .notEnoughSpace(let needed, let free): return "Not enough room on this \(PlatformDevice.word): free up \(size(needed - free, rule: .up))."
        default: break
        }
        guard keep else { return "Off. Turn on Keep Ask ready to download it." }
        switch wait {
        case .forWiFi?: return "Waiting for Wi-Fi."
        case .lowDataMode?: return "Waiting for Wi-Fi without Low Data Mode."
        case .room(let more)?: return "Not enough room on this \(PlatformDevice.word): free up \(size(more, rule: .up))."
        default: return state == .stopped ? "Paused. It carries on by itself." : "Starts on Wi-Fi."
        }
    }

    /// The download didn't come through whole (the guide's words).
    static let damaged = "The download didn't come through whole. It'll start again."

    /// A phone that can run no model on it.
    static let cantRun = "This \(PlatformDevice.word) doesn't have the memory to run Ask itself. Ask can use a computer at home instead: set it up in Settings, under Ask uses."

    /// Under a question asked before the model is here.
    static let kept = "I'll answer as soon as I'm ready."

    static func notEnoughSpace(needed: Int64, free: Int64) -> String {
        "Ask needs \(size(needed, rule: .up)) free. This \(PlatformDevice.word) has \(size(free, rule: .down))."
    }

    /// What the first way in means: nothing leaves the phone.
    static let deviceLine = "A download. Nothing you ask leaves it."
    /// What goes to a model at an address, under its fields in Ask uses.
    static let addressLine = "Your question, the names of the people and things in your home, and what Ask looks up to answer it (which can include notes) go to this address."

    /// The same, naming the household's own names (the first few), so what leaves the phone is plain.
    static func addressLine(names: [String]) -> String {
        let shown = names.prefix(4)
        guard !shown.isEmpty else { return addressLine }
        let list = shown.joined(separator: ", ") + (names.count > shown.count ? " and the rest" : "")
        return "Your question, the names of the people and things in your home (\(list)), and what Ask looks up to answer it (which can include notes) go to this address."
    }
    /// What the second way in means, said truthfully.
    static let computerLine = "Ask sends it your question, the names in your home and what it looks up."

    /// One question each about the week, upcoming work, and a household detail.
    static func suggestions(animals: [String], hasVet: Bool) -> [String] {
        guard let pet = animals.first else {
            return ["What's on this weekend?", "What's on tomorrow?", "What needs doing this week?"]
        }
        return ["What's on this weekend?", "What needs doing this week?",
                hasVet ? "Who's \(possessive(pet)) vet?" : "When was \(pet) last groomed?"]
    }

    /// What it says when it couldn't answer (docs/app.md: "It never fills a gap with a guess").
    static let couldntFind = "I couldn't find that in your home."
    /// The design's line after the app closed mid-answer.
    static let closedMidAnswer = "Stopped when Homefellow closed."

    /// A failure's line in the chat, or nil when the chat shows the first-time screen instead.
    static func failure(_ f: AskFailure, onDevice: Bool) -> String? {
        switch f {
        case .noModel: nil
        case .unreachable: "Couldn't reach the computer Ask uses. Check it's on and try again."
        case .modelFailed: "The computer Ask uses didn't answer. Check its address and model in Settings."
        case .modelBroken: onDevice ? "The small model on this \(PlatformDevice.word) couldn't start." : "Ask couldn't start. Try again."
        case .tooSlow: onDevice ? "The small model on this \(PlatformDevice.word) took too long. Try again." : "The computer Ask uses didn't answer in time. Check it's on and try again."
        case .badAddress: "Check the address and model name in Settings."
        case .notHomeNetwork: notHomeNetwork
        case .questionTooLong: "That question is too long. Try a shorter one."
        case .other: "That didn't work. Try again."
        }
    }

    /// A plain http address that isn't on the home network.
    static let notHomeNetwork = "That address isn't on your home network. Use an https address for anything farther away."

    /// What an answer that ended without words says, by how it ended. Never a guess, and never "couldn't find"
    /// for a question it simply couldn't finish.
    static func ended(_ ending: Ending?) -> String {
        switch ending {
        case .stopped?: "Stopped."
        case .cutOff?: "That answer ran too long to show. Try asking for less at once."
        case .timedOut?: "That took too long. Try again, or ask something smaller."
        case .gaveUp?: "I couldn't answer that. Try asking another way."
        case .answered?, nil: couldntFind
        }
    }

    /// Settings' Test: "It answered in 1.2 s.", or what went wrong, in a line.
    static func tested(seconds: Double?, failure: AskFailure? = nil) -> String {
        if let seconds { return String(format: "It answered in %.1f s.", seconds) }
        switch failure {
        case .modelFailed?: return "That address answered, but not with that model. Check the model's name."
        case .badAddress?: return "Check the address and model name."
        case .notHomeNetwork?: return notHomeNetwork
        case .tooSlow?: return "That address didn't answer in time."
        default: return "Couldn't reach that address. Check it and try again."
        }
    }
}

extension String {
    /// "This weekend" in the middle of a sentence is "this weekend".
    var lowercasedFirst: String {
        guard let first else { return self }
        return first.lowercased() + dropFirst()
    }

    /// The chip's words inside "Looking at …": a name keeps its capital ("Biscuit's page"); other words don't.
    func lowercasedFirstUnlessName(_ l: LookedUp) -> String {
        if let n = l.name ?? l.asked, hasPrefix(n) { return self }
        return lowercasedFirst
    }
}

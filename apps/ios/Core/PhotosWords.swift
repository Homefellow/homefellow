import Foundation

// Shared photo picks' words, shared by the iPhone, iPad and Mac screens (docs/app.md, "The words" and "26. Photos"):
// warm, plain, short, sentence case, no exclamation marks. Also the names of a holiday card kit's files. Foundation
// only: this folder is compiled for macOS too.

enum PhotosWords {
    /// The place's name, in Home, Settings and the Mac's sidebar.
    static let title = "Photos"
    static let newCollection = "New collection"
    static let addPhotos = "Add photos"
    static let like = "Like"
    static let liked = "Liked"
    static let takeOut = "Take out"
    static let exportKit = "Export card kit"
    static let openAddressBook = "Open address book"
    static let winningPhotos = "Winning photos"
    static let greeting = "Greeting"
    static let greetingExample = "Warm wishes from the Riveras"
    static let addressesFor = "Addresses for"
    static let includeCardList = "Add the card list"
    static let onlyComplete = "Only complete addresses"
    static let noCollections = "No collections yet"
    static let noFrames = "No frames yet"
    static let noPhotos = "No photos yet"
    /// A proof that hasn't come from the phone that picked it yet: an ordinary wait.
    static let catchingUp = "Catching up"
    /// A photo kept in the family's photo library at home (a home hub), with no proof here.
    static let atHome = "In the photo library at home"
    static let couldntLoad = "Couldn't open the photos. Try again."
    static let notHereAnyMore = "That collection isn't here any more."

    // MARK: Kinds

    /// A kind as a badge and in the kind menu: "Collection", "Holiday cards", "Frame".
    static func kind(_ kind: PhotoCollectionKind) -> String {
        switch kind {
        case .collection: "Collection"
        case .holidayCard: "Holiday cards"
        case .frame: "Frame"
        }
    }

    /// A collection's kind as a badge, a word from a newer app as "Collection".
    static func kind(of c: PhotoCollection) -> String { kind(c.kindValue ?? .collection) }

    /// A group of collections in the list: "Holiday cards", "Collections", "Frames".
    static func group(_ kind: PhotoCollectionKind) -> String {
        switch kind {
        case .collection: "Collections"
        case .holidayCard: "Holiday cards"
        case .frame: "Frames"
        }
    }

    /// What each kind is for, under its name in the kind menu.
    static func kindDetail(_ kind: PhotoCollectionKind) -> String {
        switch kind {
        case .collection: "Photos to pick from together."
        case .holidayCard: "The photos for this year's card."
        case .frame: "Shown on the family screen."
        }
    }

    /// The groups in the order the list shows them.
    static let groupOrder: [PhotoCollectionKind] = [.holidayCard, .collection, .frame]

    /// The collections of each kind, in the list's order; a kind from a newer app goes with the collections.
    static func grouped(_ collections: [PhotoCollection]) -> [PhotoCollectionGroup] {
        groupOrder.compactMap { k in
            let these = collections.filter { ($0.kindValue ?? .collection) == k }
            return these.isEmpty ? nil : PhotoCollectionGroup(kind: k, collections: these)
        }
    }

    // MARK: Counts

    /// "12 of 60": how full a collection is.
    static func count(_ c: PhotoCollection) -> String { "\(c.pickCount) of \(PhotoLimits.maxPicks)" }

    /// "No photos yet", "1 photo", "12 photos".
    static func photos(_ n: Int) -> String {
        switch n {
        case 0: noPhotos
        case 1: "1 photo"
        default: "\(n) photos"
        }
    }

    /// "1 like", "3 likes".
    static func likes(_ n: Int) -> String { n == 1 ? "1 like" : "\(n) likes" }

    /// A collection's second line: "2026 · 12 photos · 9 likes".
    static func line(_ c: PhotoCollection) -> String {
        var parts: [String] = []
        if let y = c.year { parts.append(y) }
        parts.append(photos(c.pickCount))
        if c.voteCount > 0 { parts.append(likes(c.voteCount)) }
        return parts.joined(separator: " · ")
    }

    /// Who likes a photo, by name: "Sam likes this", "Sam and Jo like this", "Sam, Jo and Nora like this".
    static func likedBy(_ names: [String]) -> String {
        switch names.count {
        case 0: return "No likes yet"
        case 1: return "\(names[0]) likes this"
        default: return "\(names.dropLast().joined(separator: ", ")) and \(names[names.count - 1]) like this"
        }
    }

    /// A sort's name.
    static func sort(_ s: PhotoSort) -> String {
        switch s {
        case .mostLiked: "Most liked"
        case .newest: "Newest"
        }
    }

    /// "Taken July 4, 2026", "Taken July 2026", "Taken 2026".
    static func taken(_ text: String?) -> String? {
        guard let text, !text.isEmpty else { return nil }
        let parts = text.split(separator: "-").compactMap { Int($0) }
        let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
        switch parts.count {
        case 3 where (1...12).contains(parts[1]): return "Taken \(months[parts[1] - 1]) \(parts[2]), \(parts[0])"
        case 2 where (1...12).contains(parts[1]): return "Taken \(months[parts[1] - 1]) \(parts[0])"
        case 1: return "Taken \(parts[0])"
        default: return nil
        }
    }

    // MARK: Choosing the best, on this iPhone, iPad or Mac alone

    static let hideSimilar = "Hide similar shots"
    /// The filter menu's name.
    static let show = "Show"
    static let fromApplePhotos = "From Apple Photos…"
    static let fromFiles = "From files…"
    static let curateFolder = "Curate a folder…"
    /// The Mac's Curate a folder sheet.
    static let curateTitle = "Curate a folder"
    static let chooseFolder = "Choose a folder…"
    static let chooseAnother = "Choose another…"
    static let dropFolder = "Drop a folder of photos here"
    static let noPhotosInFolder = "No photos in that folder. Try another."
    /// Photos dropped on Curate a folder one by one, rather than a folder.
    static let droppedPhotos = "Photos dropped here"

    /// How many are chosen: "3 photos chosen".
    static func chosen(_ n: Int) -> String { n == 1 ? "1 photo chosen" : "\(n) photos chosen" }

    /// An order's name: "Most liked", "Newest", "Best shots". (Named apart from `sort(_:)`, so `.mostLiked` alone is
    /// never ambiguous.)
    static func order(_ s: PhotoCurationSort) -> String {
        switch s {
        case .mostLiked: "Most liked"
        case .newest: "Newest"
        case .bestShots: "Best shots"
        }
    }

    /// Which photos show: "All photos", "Group shots", "With people", "Scenery".
    static func filter(_ f: PhotoCurationFilter) -> String {
        switch f {
        case .all: "All photos"
        case .groupShots: "Group shots"
        case .withPeople: "With people"
        case .scenery: "Scenery"
        }
    }

    /// When a filter leaves nothing: "No group shots here".
    static func noneShown(_ f: PhotoCurationFilter) -> String {
        switch f {
        case .all: "No photos here"
        case .groupShots: "No group shots here"
        case .withPeople: "No photos with people here"
        case .scenery: "No scenery here"
        }
    }

    /// While photos are looked through: "Looking through 18 of 64 photos…".
    static func lookingThrough(_ p: PhotoCurationProgress) -> String {
        p.total == 1 ? "Looking through 1 photo…" : "Looking through \(max(1, p.done)) of \(p.total) photos…"
    }

    /// A folder being curated: "Lake trip · 64 photos", or, past the most at once, "Lake trip · the first 300 photos".
    static func folderLine(_ name: String, count: Int, more: Bool) -> String {
        more ? "\(name) · the first \(count) photos" : "\(name) · \(photos(count))"
    }

    /// The Curate a folder sheet's button: "Add 4 to 2026 holiday cards".
    static func addChosen(_ n: Int, to title: String) -> String { n == 0 ? "Add to \(title)" : "Add \(n) to \(title)" }

    /// How many more a collection takes: "Room for 4 more photos".
    static func room(_ n: Int) -> String { n == 1 ? "Room for 1 more photo" : "Room for \(n) more photos" }

    // MARK: Adding photos

    /// "This collection has 60 photos. Take one out to add another."
    static let full = "This collection has \(PhotoLimits.maxPicks) photos. Take one out to add another."

    /// What adding photos did: "Added 3 photos", "Already here", "Added 2 photos. The collection is full now.".
    static func added(_ r: PhotoPicksAdded) -> String {
        var first: String
        if r.added > 0 {
            first = r.added == 1 ? "Added 1 photo" : "Added \(r.added) photos"
        } else if r.already > 0 && r.refusal == nil && r.unreadable == 0 {
            return r.already == 1 ? "That photo is here already" : "Those photos are here already"
        } else {
            first = ""
        }
        var rest: [String] = []
        if let refusal = r.refusal { rest.append(pickFailed(refusal)) }
        if r.unreadable > 0 { rest.append(r.unreadable == 1 ? "One couldn't be read." : "\(r.unreadable) couldn't be read.") }
        if first.isEmpty { return rest.joined(separator: " ").isEmpty ? "Nothing was added." : rest.joined(separator: " ") }
        first += "."
        return ([first] + rest).joined(separator: " ")
    }

    /// The words for a photo that couldn't be picked.
    static func pickFailed(_ error: Error) -> String {
        guard let r = error as? CoreRefusal else {
            if error is PhotosProof.Failure { return "That photo couldn't be read. Try another." }
            return "That didn't work. Try again."
        }
        switch r.code {
        case .tooMany: return full
        case .recordChanged: return "The collection changed. Choose where to add the photos again."
        case .tooLong: return "That photo is too big. Try another."
        case .notThere: return notHereAnyMore
        case .unreadable, .fileUnreadable, .fileBadKind, .fileDamaged: return "That photo couldn't be read. Try another."
        default: return r.words(for: .saving) ?? "That didn't work. Try again."
        }
    }

    /// The words for a collection that couldn't be saved.
    static func saveFailed(_ error: Error) -> String {
        guard let r = error as? CoreRefusal else { return "That didn't work. Try again." }
        switch r.code {
        case .recordChanged: return "This collection changed. Check the latest details and photos before saving."
        case .blank: return "Give it a title."
        case .tooLong: return "That's longer than Homefellow keeps. Shorten it and try again."
        case .outOfRange: return "Choose a year between 1900 and 2999."
        case .unknownWord: return "Choose Collection, Holiday cards or Frame."
        case .notThere: return notHereAnyMore
        default: return r.words(for: .saving) ?? "That didn't work. Try again."
        }
    }

    /// The years offered for a collection: last year, this year and next.
    static func years(around today: Day) -> [String] {
        [today.year - 1, today.year, today.year + 1].map(String.init)
    }

    // MARK: Holiday cards

    /// The card year a collection is for: its own, or this year's.
    static func cardYear(_ c: PhotoCollection, today: Day) -> String { c.year ?? String(today.year) }

    /// "18 on the 2026 card list · 2 missing an address", from that year's card list.
    static func cardList(_ onList: [Contact], year: String) -> String {
        guard !onList.isEmpty else { return "Nobody on the \(year) card list yet" }
        let missing = onList.filter(\.isMissingAddress).count
        var parts = ["\(onList.count) on the \(year) card list"]
        if missing > 0 { parts.append("\(missing) missing an address") }
        return parts.joined(separator: " · ")
    }

    /// What a card kit holds: "4 photos · 18 households".
    static func kit(photos n: Int, households: Int?) -> String {
        var parts = [n == 1 ? "1 photo" : "\(n) photos"]
        if let households { parts.append(ContactsWords.households(households)) }
        return parts.joined(separator: " · ")
    }

    /// After a kit is saved: "Saved 4 photos and 18 households", "Saved 4 photos".
    static func kitSaved(photos n: Int, households: Int?) -> String {
        let p = n == 1 ? "1 photo" : "\(n) photos"
        guard let households else { return "Saved \(p)" }
        return "Saved \(p) and \(ContactsWords.households(households))"
    }

    /// The words for a kit that couldn't be made.
    static let kitFailed = "That card kit couldn't be saved there. Try another place."

    // MARK: A card kit's files

    /// A winning photo's file: `01-at-the-lake.jpg`, or `01-photo.jpg` with no caption (`ext` for a print-size
    /// original kept as another kind: `01-at-the-lake.heic`).
    static func photoFileName(index: Int, caption: String?, ext: String = "jpg") -> String {
        let name = slug(caption ?? "").isEmpty ? "photo" : slug(caption ?? "")
        return String(format: "%02d-", index + 1) + name + "." + ext
    }

    /// Under a card kit's count, when some of its photos are the home library's originals: "2 at print size from the
    /// home library".
    static func printSize(_ n: Int) -> String {
        n == 1 ? "1 at print size from the home library" : "\(n) at print size from the home library"
    }

    /// The card list's file: `recipients-shutterfly-2026.csv`.
    static func recipientsFileName(_ format: ExportFormat, year: String) -> String {
        "recipients-\(format.rawValue)-\(year).csv"
    }

    /// The greeting's file.
    static let notesFileName = "card-notes.txt"

    /// The kit's folder: `card-kit-2026`.
    static func kitFolderName(year: String?) -> String {
        guard let year, !year.isEmpty else { return "card-kit" }
        return "card-kit-\(year)"
    }

    /// Words as a file name's part: lower case letters and digits joined by hyphens, at most 40 characters.
    /// "At the lake, July!" is `at-the-lake-july`.
    static func slug(_ text: String) -> String {
        let plain = text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX")).lowercased()
        var out = ""
        var gap = false
        for ch in plain {
            if ch.isASCII && (ch.isLetter || ch.isNumber) {
                if gap && !out.isEmpty { out.append("-") }
                out.append(ch)
                gap = false
            } else {
                gap = true
            }
        }
        guard out.count > 40 else { return out }
        let cut = String(out.prefix(40))
        return cut.hasSuffix("-") ? String(cut.dropLast()) : cut
    }
}

/// The collections of one kind, as the list groups them.
struct PhotoCollectionGroup: Identifiable, Hashable, Sendable {
    let kind: PhotoCollectionKind
    let collections: [PhotoCollection]

    var id: PhotoCollectionKind { kind }
}

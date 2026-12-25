import Foundation

// Meet the family and Pets and cars (docs/app.md sections 2 and 3), as what's been said so far and the beat the
// strip is on. Everything said is kept on the phone as it's given, so quitting mid-way and opening again returns to
// the same beat with everyone still on the page ("Welcome back."). The household itself is started at the turn to
// the week, when the core is first needed: the people, pets and cars go in then, in one go (SetupApply.swift).

/// What someone or something on the cast page is.
enum CastKind: String, Codable, Hashable, Sendable {
    case person, pet, vehicle
}

/// A picture as setup holds it: the letter (where everyone starts, and a finished choice), a painted face, or a
/// photo kept as a file on this phone until the household is started.
enum DraftPicture: Codable, Hashable, Sendable {
    case letter
    case face(String)
    /// The photo's file name in `SetupDraft.photoFolder`.
    case photo(String)

    /// What `PictureView` shows: a face's name; nil for the letter (a photo is shown from its file instead).
    var faceName: String? { if case .face(let f) = self { f } else { nil } }
}

/// One on the cast page.
struct CastMember: Codable, Hashable, Identifiable, Sendable {
    /// A random id made on this phone (32 hex), which picks the letter's fill.
    let id: String
    let kind: CastKind
    var name: String
    /// adult or child; nil until said (Skip leaves it so).
    var role: String?
    var picture: DraftPicture = .letter
    /// For a pet: dog, cat, bird, fish, rabbit, other. For a vehicle: car, motorcycle, bicycle, other.
    var kindWord: String?
    /// Optional chosen person/pet colour word (`teal`, `violet`, `orange`, `blue`, `rose`, `green`, …).
    var colour: String? = nil

    static func newID() -> String { UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased() }
}

/// What a yes, no or skip said about a list (docs/app.md section 3: No records none, Skip leaves it unknown).
enum ListAnswer: String, Codable, Hashable, Sendable {
    case unknown, none, complete
}

/// The beat the strip is on, in the order a family meets them.
enum Beat: Codable, Hashable, Sendable {
    case household
    case you
    /// "A picture for you" or "A picture for Jo"; for a pet, "A picture for Biscuit".
    case picture(String)
    case whoElse
    /// "Jo is": a grown-up or a child.
    case role(String)
    case pets
    case petName
    /// "Biscuit is a".
    case petKind(String)
    case morePets
    case cars
    case carName
    /// "The Honda is a".
    case carKind(String)
    case moreCars
    /// Changing a name on the page ("Change name", the field filled in).
    case rename(String)
    /// The page turns to the week.
    case turned
}

extension Beat {
    /// The one on the page this beat is about, if it's about one.
    var about: String? {
        switch self {
        case .picture(let id), .role(let id), .petKind(let id), .carKind(let id), .rename(let id): id
        default: nil
        }
    }
}

/// The previous setup asked a person's birthday before their picture. Read
/// only the step's member ID. A draft never supplies the household's birthday.
private struct SavedBeat: Decodable {
    private enum Retired: Decodable { case birthday(String) }
    let value: Beat

    init(from decoder: Decoder) throws {
        if let retired = try? Retired(from: decoder), case .birthday(let id) = retired {
            value = .picture(id)
        } else {
            value = try Beat(from: decoder)
        }
    }
}

/// Everything said in setup so far, and where the strip is.
struct SetupDraft: Codable, Hashable, Sendable {
    var household = ""
    /// Everyone on the page, in the order they were added; the first person is this phone's.
    var cast: [CastMember] = []
    var beat: Beat = .household
    /// Someone tapped on the page, whose beats are open again; the strip goes back to `beat` after.
    var editing: String?
    /// Where the strip goes back to once an edit is done.
    var resume: Beat?
    var pets: ListAnswer = .unknown
    var cars: ListAnswer = .unknown
    /// Set once a photo has been used, so "Photos stay on your family's phones." shows the first time only.
    var photoUsed = false
    /// A name taken off the page by Back (someone just added), to put back in the field.
    var typedBack: String?
    /// Who's already in the household, by their id here: so starting again after it stopped adds no one twice.
    var applied: [String: RowID] = [:]

    /// This phone's person: the first one added.
    var me: CastMember? { cast.first { $0.kind == .person } }
    var people: [CastMember] { cast.filter { $0.kind == .person } }
    var you: CastMember? { people.first { $0.role == "adult" } }
    var hasChildren: Bool { people.contains { $0.role == "child" } }

    func member(_ id: String) -> CastMember? { cast.first { $0.id == id } }

    mutating func update(_ id: String, _ change: (inout CastMember) -> Void) {
        guard let i = cast.firstIndex(where: { $0.id == id }) else { return }
        change(&cast[i])
    }

    // MARK: Moving through the beats

    /// The household's name is given.
    mutating func nameHousehold(_ name: String) {
        household = name.trimmed
        guard !household.isEmpty else { return }
        // Always the next step, with your name already in it if it was said: Back and Next go one step at a time.
        beat = .you
    }

    /// "Add me": this phone's person, a grown-up (the first device is an adult's; docs/formats.md section 9).
    mutating func addMe(_ name: String) {
        let name = name.trimmed
        guard !name.isEmpty else { return }
        if let me {
            update(me.id) { $0.name = name }
        } else {
            cast.insert(CastMember(id: CastMember.newID(), kind: .person, name: name, role: "adult"), at: 0)
        }
        beat = .picture(me!.id)
    }

    /// "Add Jo": someone else, then who they are.
    mutating func addPerson(_ name: String, id: String = CastMember.newID()) {
        let name = name.trimmed
        guard !name.isEmpty else { return }
        let m = CastMember(id: id, kind: .person, name: name)
        cast.append(m)
        beat = .role(m.id)
    }

    /// "A grown-up" or "A child"; nil is Skip.
    mutating func setRole(_ id: String, _ role: String?) {
        if let role { update(id) { $0.role = role } }
        beat = .picture(id)
    }

    /// "Change name": the field, filled in.
    mutating func startRename(_ id: String) {
        guard member(id) != nil, beat != .turned else { return }
        if editing == nil { resume = beat }
        editing = id
        beat = .rename(id)
    }

    /// The name changed (or kept, if blank): back to where setup was.
    mutating func rename(_ id: String, _ name: String) {
        let name = name.trimmed
        if !name.isEmpty { update(id) { $0.name = name } }
        finishEditing()
    }

    /// A face or a photo chosen, or Next (keeps what's chosen, the letter to start).
    mutating func setPicture(_ id: String, _ picture: DraftPicture?) {
        if let picture {
            update(id) { $0.picture = picture }
            if case .photo = picture { photoUsed = true }
        }
        guard let m = member(id) else { return }
        if editing == id {
            finishEditing()
            return
        }
        switch m.kind {
        case .person: beat = .whoElse
        case .pet: beat = .morePets
        case .vehicle: beat = .moreCars
        }
    }

    /// "That's everyone" (or "It's just me").
    mutating func thatsEveryone() { beat = .pets }

    /// Any pets? Yes, No, or nil for Skip.
    mutating func answerPets(_ yes: Bool?) {
        switch yes {
        case true?: beat = .petName
        case false?: pets = .none; beat = .cars
        case nil: pets = .unknown; beat = .cars
        }
    }

    mutating func addPet(_ name: String, id: String = CastMember.newID()) {
        let name = name.trimmed
        guard !name.isEmpty else { return }
        let m = CastMember(id: id, kind: .pet, name: name)
        cast.append(m)
        beat = .petKind(m.id)
    }

    /// Dog, Cat…, or nil for Skip.
    mutating func setPetKind(_ id: String, _ kind: String?) {
        if let kind { update(id) { $0.kindWord = kind } }
        beat = .picture(id)
    }

    /// Any more pets? Yes asks the next name; No means that's all of them.
    mutating func answerMorePets(_ yes: Bool) {
        if yes { beat = .petName } else { pets = .complete; beat = .cars }
    }

    mutating func answerCars(_ yes: Bool?) {
        switch yes {
        case true?: beat = .carName
        case false?: cars = .none; beat = .turned
        case nil: cars = .unknown; beat = .turned
        }
    }

    mutating func addCar(_ name: String, id: String = CastMember.newID()) {
        let name = name.trimmed
        guard !name.isEmpty else { return }
        let m = CastMember(id: id, kind: .vehicle, name: name)
        cast.append(m)
        beat = .carKind(m.id)
    }

    /// Car, Motorcycle…, or nil for Skip. A car gets a painted vehicle chosen to match its kind; setup doesn't ask.
    mutating func setCarKind(_ id: String, _ kind: String?) {
        // Skip while changing a car keeps what it was.
        if kind == nil, editing == id { finishEditing(); return }
        update(id) {
            $0.kindWord = kind
            $0.picture = Self.vehicleFace(kind).map(DraftPicture.face) ?? .letter
        }
        if editing == id { finishEditing(); return }
        beat = .moreCars
    }

    mutating func answerMoreCars(_ yes: Bool) {
        if yes { beat = .carName } else { cars = .complete; beat = .turned }
    }

    /// Tapping someone on the page opens their beats again (who they are, their picture) with what's said already
    /// chosen, and Change name.
    mutating func edit(_ id: String) {
        guard let m = member(id), beat != .turned else { return }
        if editing == nil { resume = beat }
        editing = id
        switch m.kind {
        case .person: beat = m.id == me?.id ? .picture(id) : .role(id)
        case .pet: beat = .petKind(id)
        case .vehicle: beat = .carKind(id)
        }
    }

    /// Back to where setup was before someone was tapped.
    mutating func finishEditing() {
        beat = resume ?? .whoElse
        editing = nil
        resume = nil
    }

    /// "Remove Jo": takes them off the page.
    mutating func remove(_ id: String) {
        let kind = member(id)?.kind
        cast.removeAll { $0.id == id }
        if editing == id { finishEditing() }
        // Never left on a beat about someone no longer on the page.
        if beat.about == id {
            switch kind {
            case .pet?: beat = .morePets
            case .vehicle?: beat = .moreCars
            default: beat = .whoElse
            }
        }
    }

    /// Back, from the second beat on: the beat before this one.
    mutating func back() {
        if editing != nil { finishEditing(); return }
        switch beat {
        case .household: break
        case .you: beat = .household
        case .picture(let id):
            guard let m = member(id) else { beat = .whoElse; return }
            beat = m.kind == .pet ? .petKind(id) : id == me?.id ? .you : .role(id)
        case .whoElse:
            beat = people.last.map { .picture($0.id) } ?? .you
        // Someone just added: off the page again, their name back in the field.
        case .role(let id): typedBack = member(id)?.name; cast.removeAll { $0.id == id }; beat = .whoElse
        case .rename: finishEditing()
        case .pets: beat = .whoElse
        case .petName: beat = .pets
        case .petKind(let id): typedBack = member(id)?.name; remove(id); beat = .petName
        case .morePets: beat = cast.last(where: { $0.kind == .pet }).map { .picture($0.id) } ?? .pets
        case .cars: beat = pets == .complete ? .morePets : .pets
        case .carName: beat = .cars
        case .carKind(let id): typedBack = member(id)?.name; remove(id); beat = .carName
        case .moreCars: beat = cast.last(where: { $0.kind == .vehicle }).map { .carKind($0.id) } ?? .cars
        case .turned: beat = .moreCars
        }
    }

    // MARK: What the page says

    /// The line under someone on the page: "That's you.", "A child.", "A grown-up.", "The dog.".
    func line(for m: CastMember) -> String? {
        switch m.kind {
        case .person:
            // Who they are.
            var lines: [String] = []
            if m.id == me?.id { lines.append("That's you.") }
            else if m.role == "child" { lines.append("A child.") }
            else if m.role == "adult" { lines.append("A grown-up.") }
            return lines.isEmpty ? nil : lines.joined(separator: "\n")
        case .pet:
            let same = cast.filter { $0.kind == .pet && $0.kindWord == m.kindWord }.count
            switch m.kindWord {
            case "dog": return same > 1 ? "A dog." : "The dog."
            case "cat": return "A cat."
            case "bird": return "A bird."
            case "fish": return "A fish."
            case "rabbit": return "A rabbit."
            default: return "A pet."
            }
        case .vehicle:
            let same = cast.filter { $0.kind == .vehicle && $0.kindWord == m.kindWord }.count
            switch m.kindWord {
            case "car": return same > 1 ? "A car." : "The car."
            case "bicycle": return "A bike."
            case "motorcycle": return "A motorcycle."
            default: return nil
            }
        }
    }

    /// The painted vehicle for a kind (docs/app.md section 3): the small car for a car, the bicycle for a bicycle.
    static func vehicleFace(_ kind: String?) -> String? {
        switch kind {
        case "car": "thing-vehicle-car"
        case "motorcycle": "thing-vehicle-motorbike"
        case "bicycle": "vehicle-bike"
        default: nil
        }
    }

    // MARK: Kept on the phone (backup-excluded under AppStorage.root; UserDefaults overload kept for unit tests)

    private static let key = "setup.draft"

    /// What was said before the app was last closed, if setup was under way.
    static func load(_ defaults: UserDefaults? = nil) -> SetupDraft? {
        if let defaults {
            guard let data = defaults.data(forKey: key) else { return nil }
            return try? JSONDecoder().decode(SetupDraft.self, from: data)
        }
        if let data = try? Data(contentsOf: AppStorage.setupDraftFile) {
            return try? JSONDecoder().decode(SetupDraft.self, from: data)
        }
        // Clean up any pre-v1 draft left in iCloud-backed UserDefaults.
        if UserDefaults.standard.object(forKey: key) != nil {
            UserDefaults.standard.removeObject(forKey: key)
        }
        return nil
    }

    /// Keeps what's been said, at once, inside the backup-excluded app directory.
    func save(_ defaults: UserDefaults? = nil) {
        guard let data = try? JSONEncoder().encode(self) else { return }
        if let defaults {
            defaults.set(data, forKey: Self.key)
            return
        }
        _ = AppStorage.root
        try? data.write(to: AppStorage.setupDraftFile, options: .atomic)
        UserDefaults.standard.removeObject(forKey: Self.key)
    }

    /// Forgets the draft and its photos: the household has them now, or setup was given up.
    static func clear(_ defaults: UserDefaults? = nil) {
        if let defaults {
            defaults.removeObject(forKey: key)
        } else {
            try? FileManager.default.removeItem(at: AppStorage.setupDraftFile)
            UserDefaults.standard.removeObject(forKey: key)
        }
        try? FileManager.default.removeItem(at: photoFolder)
    }

    /// Where setup keeps photos until the household is started (backup-excluded).
    static var photoFolder: URL {
        AppStorage.setupPhotos
    }
}

extension SetupDraft {
    /// Keep V1's synthesized encoding. Reading a draft never writes back to
    /// the saved copy or creates a new ID for an answer already applied.
    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        household = try fields.decode(String.self, forKey: .household)
        cast = try fields.decode([CastMember].self, forKey: .cast)
        beat = try fields.decode(SavedBeat.self, forKey: .beat).value
        editing = try fields.decodeIfPresent(String.self, forKey: .editing)
        resume = try fields.decodeIfPresent(SavedBeat.self, forKey: .resume)?.value
        pets = try fields.decode(ListAnswer.self, forKey: .pets)
        cars = try fields.decode(ListAnswer.self, forKey: .cars)
        photoUsed = try fields.decode(Bool.self, forKey: .photoUsed)
        typedBack = try fields.decodeIfPresent(String.self, forKey: .typedBack)
        applied = try fields.decode([String: RowID].self, forKey: .applied)

        var ids: Set<String> = []
        for member in cast {
            guard !member.id.isEmpty, ids.insert(member.id).inserted else {
                throw DecodingError.dataCorruptedError(forKey: .cast, in: fields,
                                                       debugDescription: "Missing or repeated setup member")
            }
            if case .photo(let file) = member.picture,
               file.isEmpty || file == "." || file == ".." || file.contains("/") || file.utf8.contains(0) {
                throw DecodingError.dataCorruptedError(forKey: .cast, in: fields,
                                                       debugDescription: "Expected a draft photo file name")
            }
        }
    }
}

extension String {
    /// Without spaces at either end.
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}

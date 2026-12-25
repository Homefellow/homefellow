import Foundation

/// Labels for the original saved step-by-step drafts.
enum MeetFamilyRules {
    /// How near the week is, said lightly over the last two questions; never a count of steps.
    static func nearTheEnd(_ beat: Beat) -> String? {
        switch beat {
        case .pets: "Two quick ones, then your week."
        case .cars: "Last one, then your week."
        default: nil
        }
    }

    /// The dashed circle's words: "You" until you're on the page, "Who else?" while people are being added, then
    /// gone after That's everyone, except while a pet's or a car's name is typed into it.
    static func nextCircleLabel(beat: Beat, meAdded: Bool, everyoneSaid: Bool, typed: String) -> String? {
        if beat == .turned { return nil }
        if !typed.isEmpty { return typed }
        if !meAdded { return "You" }
        if case .rename = beat { return everyoneSaid ? nil : "Who else?" }
        if beat == .petName || beat == .carName { return "" }
        return everyoneSaid ? nil : "Who else?"
    }

    /// The forward button on a name beat: its words, and whether there's an answer yet.
    static func nameButton(beat: Beat, typed: String, people: Int) -> (title: String, enabled: Bool)? {
        let has = !typed.isEmpty
        switch beat {
        case .household: return ("Next", has)
        case .you: return ("Add me", has)
        case .whoElse: return has ? ("Add \(typed)", true) : (people <= 1 ? "It's just me" : "That's everyone", true)
        case .petName: return (has ? "Add \(typed)" : "Add it", has)
        case .carName: return ("Add it", has)
        default: return nil
        }
    }
}

extension SetupDraft {
    /// Keeps a fitted photo as a file until the household starts, and returns its name.
    static func keepPhoto(_ image: PlatformImage) -> String? {
        guard let data = image.draftJPEG() else { return nil }
        let name = UUID().uuidString + ".jpg"
        do {
            try FileManager.default.createDirectory(at: photoFolder, withIntermediateDirectories: true)
            try data.write(to: photoFolder.appendingPathComponent(name), options: .atomic)
            return name
        } catch {
            return nil
        }
    }
}

extension CastMember {
    /// What the shared face tray calls it.
    var entityType: EntityType {
        switch kind {
        case .person: .person
        case .pet: .animal
        case .vehicle: .vehicle
        }
    }

    /// A photo setup is keeping for them, to show in the tray.
    var photoImage: PlatformImage? {
        guard case .photo(let file) = picture else { return nil }
        return PlatformImage.loadFromFile(SetupDraft.photoFolder.appendingPathComponent(file).path)
    }
}

import Foundation
import Observation
import UIKit

// What setup does when a photo can't be saved at the turn to the week: the photo isn't dropped. Its file is kept,
// setup carries on, and the week says whose photo wasn't saved, with Try again. And the saves at the turn are each
// sent with a token of their own, the draft person's id, so a retry after the app stopped half way is the same save
// and never a second Jo.

/// The photos waiting to be saved after the turn.
@MainActor
@Observable
final class SetupPhotosWaiting {
    static let shared = SetupPhotosWaiting()

    /// One photo: whose, and its file.
    struct Waiting: Codable, Hashable, Identifiable {
        let id: RowID
        let name: String
        let file: String
    }

    private(set) var waiting: [Waiting]
    private static let key = "setup.photosWaiting"

    init(defaults: UserDefaults? = nil) {
        if let defaults {
            waiting = (defaults.data(forKey: Self.key)).flatMap { try? JSONDecoder().decode([Waiting].self, from: $0) } ?? []
        } else {
            waiting = (try? Data(contentsOf: AppStorage.setupPhotosWaitingFile))
                .flatMap { try? JSONDecoder().decode([Waiting].self, from: $0) } ?? []
            if UserDefaults.standard.object(forKey: Self.key) != nil {
                UserDefaults.standard.removeObject(forKey: Self.key)
            }
        }
    }

    /// Where waiting photos are kept: apart from the draft's, which goes once the household starts (backup-excluded).
    static var folder: URL {
        AppStorage.setupPhotosWaiting
    }

    /// Keeps a photo that couldn't be saved: its file moves out of the draft's folder.
    func keep(id: RowID, name: String, draftFile: String) {
        let from = SetupDraft.photoFolder.appendingPathComponent(draftFile)
        try? FileManager.default.createDirectory(at: Self.folder, withIntermediateDirectories: true)
        try? FileManager.default.moveItem(at: from, to: Self.folder.appendingPathComponent(draftFile))
        waiting.removeAll { $0.id == id }
        waiting.append(Waiting(id: id, name: name, file: draftFile))
        save()
    }

    /// Try again: saved, it goes from the list and its file is removed.
    func retry(_ w: Waiting, store: HomeStore) async {
        let url = Self.folder.appendingPathComponent(w.file)
        guard let image = UIImage(contentsOfFile: url.path) else {
            forget(w)
            return
        }
        do {
            _ = try await store.setPhoto(image, for: w.id)
            forget(w)
            Haptics.success()
        } catch {}
    }

    private func forget(_ w: Waiting) {
        try? FileManager.default.removeItem(at: Self.folder.appendingPathComponent(w.file))
        waiting.removeAll { $0.id == w.id }
        save()
    }

    private func save() {
        guard let data = try? JSONEncoder().encode(waiting) else { return }
        _ = AppStorage.root
        if waiting.isEmpty {
            try? FileManager.default.removeItem(at: AppStorage.setupPhotosWaitingFile)
        } else {
            try? data.write(to: AppStorage.setupPhotosWaitingFile, options: .atomic)
        }
        UserDefaults.standard.removeObject(forKey: Self.key)
    }
}

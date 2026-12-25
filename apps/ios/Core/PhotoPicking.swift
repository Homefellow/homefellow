import Foundation
import PhotosUI
import SwiftUI

extension HomeStore {
    func photoDestination(_ album: PhotoCollection) -> PhotoDestination {
        PhotoDestination(id: album.id, destination: album.destination, access: accessGeneration)
    }

    /// File handoff can also create a collection before adding the photos.
    func newPhotoDestination(_ id: RowID) async throws -> PhotoDestination {
        let access = accessGeneration
        let page = try await read { try await $0.photoCollection(id) }
        try checkAccess(access)
        guard page.collection.id == id else { throw PhotoDestination.changed }
        return photoDestination(page.collection)
    }

    func canAddPhotos(to target: PhotoDestination) -> Bool {
        target.access == accessGeneration && target.destination?.isEmpty == false && !Task.isCancelled
    }

    /// Keep only six originals at a time and carry the same target through
    /// every batch, including the wait for an iCloud download.
    func addApplePhotos(_ items: [PhotosPickerItem], to target: PhotoDestination,
                        progress: (Int, Int) -> Void) async -> PhotoPicksAdded {
        var total = PhotoPicksAdded()
        for start in stride(from: 0, to: items.count, by: 6) {
            var inputs: [PhotoInput] = []
            for (i, item) in items[start..<min(start + 6, items.count)].enumerated() {
                guard canAddPhotos(to: target) else { return PhotoPicksAdded(refusal: PhotoDestination.changed) }
                progress(start + i + 1, items.count)
                if let data = try? await item.loadTransferable(type: Data.self) {
                    inputs.append(.data(data))
                } else {
                    total.unreadable += 1
                }
            }
            let result = await addPhotoPicks(inputs, to: target)
            total.added += result.added
            total.already += result.already
            total.unreadable += result.unreadable
            total.entries += result.entries
            total.refusal = result.refusal
            if result.refusal != nil { break }
        }
        return total
    }

    /// Each proof is removed after delivery, whether the selection succeeds,
    /// the collection changes or access ends.
    func addPhotoPicks(_ photos: [PhotoInput], to target: PhotoDestination,
                       progress: ((Int, Int) -> Void)? = nil) async -> PhotoPicksAdded {
        var picks: [NewPhotoPick] = []
        var result = PhotoPicksAdded()
        defer { for pick in picks { if let path = pick.path { try? FileManager.default.removeItem(at: path) } } }
        for (i, photo) in photos.enumerated() {
            guard canAddPhotos(to: target) else { return PhotoPicksAdded(refusal: PhotoDestination.changed) }
            progress?(i + 1, photos.count)
            if let proof = await Task.detached(priority: .userInitiated, operation: { photo.proof() }).value {
                picks.append(NewPhotoPick(path: proof.url, takenOn: proof.takenOn))
            } else {
                result.unreadable += 1
            }
        }
        return await deliverPhotos(picks, to: target, starting: result)
    }

    /// Local photos and home library proofs settle once per batch. An
    /// unreadable file doesn't discard good ones. A changed target stops all
    /// remaining picks, leaving earlier receipts available for Undo.
    func deliverPhotos(_ picks: [NewPhotoPick], to target: PhotoDestination,
                       starting first: PhotoPicksAdded) async -> PhotoPicksAdded {
        guard canAddPhotos(to: target) else { return PhotoPicksAdded(refusal: PhotoDestination.changed) }
        guard !picks.isEmpty else { return first }
        do {
            return try await change { core in
                var result = first
                for var pick in picks {
                    try Task.checkCancellation()
                    do {
                        pick.destination = target.destination
                        let done = try await core.addPhotoPick(target.id, pick)
                        if let entry = done.entry {
                            result.added += 1
                            result.entries.append(entry)
                        } else {
                            result.already += 1
                        }
                    } catch let refusal as CoreRefusal {
                        if [.tooLong, .unreadable, .fileUnreadable, .fileBadKind, .fileDamaged, .fileEmpty, .fileTooLarge].contains(refusal.code) {
                            result.unreadable += 1
                            continue
                        }
                        if result.refusal == nil { result.refusal = refusal }
                        break
                    }
                }
                return result
            }
        } catch is CancellationError {
            return PhotoPicksAdded(refusal: PhotoDestination.changed)
        } catch let refusal as CoreRefusal {
            var result = first
            if result.refusal == nil { result.refusal = refusal }
            return result
        } catch {
            var result = first
            result.unreadable += picks.count
            return result
        }
    }
}

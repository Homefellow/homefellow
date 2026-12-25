import Foundation

// Native proofs are short-lived files. Only the URL's path goes to the
// command, never a file URL or the contents of the selected original.
private func photoText(_ s: String?) -> String? {
    guard let t = s?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty else { return nil }
    return t
}

extension PhotoCollectionsFilter: Encodable {
    private enum CodingKeys: CodingKey { case kind, year }
    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encodeIfPresent(kind, forKey: .kind)
        try fields.encodeIfPresent(photoText(year), forKey: .year)
    }
}

struct PhotoPickForm: Encodable, Sendable {
    let collection: RowID
    let pick: NewPhotoPick

    private enum CodingKeys: CodingKey { case collection, path, file, refKey, caption, takenOn, destination }
    func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        try fields.encode(collection, forKey: .collection)
        try fields.encodeIfPresent(pick.path?.path, forKey: .path)
        try fields.encodeIfPresent(photoText(pick.file), forKey: .file)
        try fields.encodeIfPresent(photoText(pick.refKey), forKey: .refKey)
        try fields.encodeIfPresent(photoText(pick.caption), forKey: .caption)
        try fields.encodeIfPresent(photoText(pick.takenOn), forKey: .takenOn)
        try fields.encodeIfPresent(pick.destination, forKey: .destination)
    }
}

/// Remember the selected album before opening a system picker. A refresh
/// can change the highlighted row while the picker owns the window.
struct PhotoDestination: Sendable {
    let id: RowID
    let destination: String?
    let access: Int

    static let changed = CoreRefusal(code: .recordChanged, message: "Choose the collection again.", mailboxSaid: nil, looksLike: nil)
}

struct PhotoReview: Encodable, Hashable, Sendable {
    struct Before: Encodable, Hashable, Sendable {
        let title, kind: String
        let year, note, externalSource: String?
    }
    let id: RowID
    let revision: String
    let before: Before

    init(_ collection: PhotoCollection) throws {
        guard let value = photoText(collection.revision) else { throw PhotoDestination.changed }
        revision = value
        id = collection.id
        before = Before(title: collection.title, kind: collection.kind, year: collection.year,
                        note: collection.note, externalSource: collection.externalSource)
    }
}

private enum PhotoSaveKey: CodingKey { case collection, pick }

private func savedPhoto(_ key: PhotoSaveKey, _ decoder: Decoder) throws -> Done {
    let fields = try decoder.container(keyedBy: PhotoSaveKey.self)
    let saved = try Done(from: decoder)
    guard try fields.decode(RowID.self, forKey: key) == saved.id else {
        throw DecodingError.dataCorruptedError(forKey: key, in: fields, debugDescription: "The saved photo row differs")
    }
    return saved
}

struct AddedPhotoCollection: Decodable, Sendable {
    let saved: Done
    init(from decoder: Decoder) throws { saved = try savedPhoto(.collection, decoder) }
}

struct AddedPhotoPick: Decodable, Sendable {
    let saved: Done
    init(from decoder: Decoder) throws { saved = try savedPhoto(.pick, decoder) }
}

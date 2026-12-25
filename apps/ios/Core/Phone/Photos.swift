import Foundation
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// Both Apple trays use the platform image and the same three choices.
enum PictureChoice: Equatable {
    case letter
    case face(String)
    case photo(PlatformImage)
}

/// Capture the visible page once. A sync can refresh the view behind the
/// sheet, but must never refresh the revision attached to an unsaved choice.
struct PortraitDraft {
    let entity: RowID
    let access: Int
    let name: String
    let type: EntityType
    let kind: String?
    let original: String?
    let revision: String?
    var choice: PictureChoice?

    init(_ page: EntityPage, access: Int, kind: String?) {
        entity = page.id
        self.access = access
        name = page.name
        type = page.entityType
        self.kind = kind
        original = page.picture
        revision = page.editRevision
    }

    var shown: String? {
        switch choice {
        case .letter: nil
        case .face(let id): id
        default: original
        }
    }

    var photo: PlatformImage? {
        if case .photo(let image) = choice { return image }
        return nil
    }

    var changed: Bool { photo != nil || shown != original }

    func edit() throws -> EntityPageEdit {
        guard let revision, photo == nil else { throw Self.reopen }
        let picture = shown.map { Field<String>.set($0) } ?? .clear
        return EntityPageEdit(revision: revision, change: EntityChange(picture: picture))
    }

    static var reopen: CoreRefusal {
        CoreRefusal(code: .recordChanged, message: "Reopen this picture.", mailboxSaid: nil, looksLike: nil)
    }
}

extension HomeStore {
    func savePortrait(_ draft: PortraitDraft) async throws -> Done {
        guard draft.access == accessGeneration, let revision = draft.revision, draft.changed else { throw PortraitDraft.reopen }
        if let image = draft.photo {
            return try await setPhoto(image, for: draft.entity, revision: revision)
        }
        let edit = try draft.edit()
        let id = draft.entity
        return try await change { try await $0.editEntity(id, edit) }
    }
}

// A photo for someone's picture (docs/app.md, "Faces"): picked with PhotosPicker or taken with the camera, fitted
// into the circle by the screen, then downscaled here and handed to the core as a file. Pictures are shown at
// most 96 pt (288 px at 3x), so 1,024 px on the long side keeps them sharp with room to crop, at a few hundred KB.

enum Photos {
    /// The longest side kept, in pixels.
    static let longestSide: CGFloat = 1024
    /// JPEG quality: small files, no visible loss at portrait sizes.
    static let quality: CGFloat = 0.82

    #if canImport(UIKit)
    /// Downscales the photo, writes it as a JPEG to a temporary file and returns where. The caller removes it.
    static func prepare(_ image: UIImage) throws -> URL {
        let size = image.size
        let scale = min(1, longestSide / max(size.width, size.height, 1))
        let target = CGSize(width: (size.width * scale).rounded(), height: (size.height * scale).rounded())
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let resized = UIGraphicsImageRenderer(size: target, format: format).image { _ in image.draw(in: CGRect(origin: .zero, size: target)) }
        guard let data = resized.jpegData(compressionQuality: quality) else { throw CocoaError(.fileWriteUnknown) }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".jpg")
        try data.write(to: url, options: .atomic)
        return url
    }

    /// The part of a photo inside the circle the person fitted it to: `offset` (points the photo was dragged) and
    /// `zoom` (1 or more) in a circle of `diameter` points that the photo first filled.
    static func crop(_ image: UIImage, diameter: CGFloat, offset: CGSize, zoom: CGFloat) -> UIImage {
        let rect = PhotoFraming.crop(image.size, diameter: diameter, offset: offset, zoom: zoom)
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        return UIGraphicsImageRenderer(size: rect.size, format: format).image { _ in
            image.draw(at: CGPoint(x: -rect.minX, y: -rect.minY))
        }
    }
    #elseif canImport(AppKit)
    /// Downscales the photo on macOS, writes it as a JPEG to a temporary file and returns where. The caller removes it.
    static func prepare(_ image: NSImage) throws -> URL {
        guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
            throw CocoaError(.fileWriteUnknown)
        }
        let width = CGFloat(cg.width)
        let height = CGFloat(cg.height)
        let scale = min(1, longestSide / max(width, height, 1))
        let targetWidth = max(1, Int((width * scale).rounded()))
        let targetHeight = max(1, Int((height * scale).rounded()))
        guard let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: targetWidth,
            pixelsHigh: targetHeight,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        ) else {
            throw CocoaError(.fileWriteUnknown)
        }
        rep.size = NSSize(width: targetWidth, height: targetHeight)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        NSGraphicsContext.current?.imageInterpolation = .high
        image.draw(in: NSRect(x: 0, y: 0, width: targetWidth, height: targetHeight),
                   from: .zero, operation: .copy, fraction: 1.0)
        NSGraphicsContext.restoreGraphicsState()
        guard let data = rep.representation(using: .jpeg, properties: [.compressionFactor: quality]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".jpg")
        try data.write(to: url, options: .atomic)
        return url
    }
    #endif
}

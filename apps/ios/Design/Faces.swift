import SwiftUI
import UIKit

// docs/app.md, "The look", "Faces": a person's or animal's picture is a photo, a painted face, or their letter
// (what everyone starts with, and a finished choice). Pictures are always round.

extension Face {
    var image: UIImage? { UIImage(named: file) }
}

/// The picture sizes the design names.
enum PictureSize: CGFloat {
    /// At the top of a page.
    case hero = 112
    /// On a page's Edit.
    case page = 96
    /// On setup's page.
    case setup = 84
    /// In Home's portrait row.
    case portrait = 64
    /// In the face tray's two rows.
    case tray = 56
    /// In a picker.
    case picker = 44
    /// In a row.
    case row = 28
    /// Beside an event.
    case event = 20

    /// How far each size grows with the text: the small ones most, so a face or a letter isn't a speck beside
    /// large words; the big ones a little.
    var mostGrowth: CGFloat {
        switch self {
        case .event, .row: 2.0
        case .picker: 1.8
        case .portrait, .tray: 1.5
        case .setup, .page, .hero: 1.25
        }
    }

    /// Its side at a text size: grown as body text grows, up to `mostGrowth`.
    func side(at typeSize: DynamicTypeSize) -> CGFloat {
        rawValue * PictureSize.growth(at: typeSize, upTo: mostGrowth)
    }

    /// How much body text has grown at a text size, capped.
    static func growth(at typeSize: DynamicTypeSize, upTo cap: CGFloat) -> CGFloat {
        let traits = UITraitCollection(preferredContentSizeCategory: UIContentSizeCategory(typeSize))
        return min(cap, max(1, UIFontMetrics(forTextStyle: .body).scaledValue(for: 1, compatibleWith: traits)))
    }
}

/// Photos drawn at the size they're shown, made off the main thread and kept: a 1024-pixel photo in a 28-point
/// row is decoded and scaled once, not on every scroll past it.
@MainActor
enum PhotoThumbnails {
    private static let cache: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 200
        return c
    }()

    private static func key(_ id: String, _ version: Int, _ pixels: Int) -> NSString { "\(id)|\(version)|\(pixels)" as NSString }

    static func cached(_ id: String, version: Int, pixels: Int) -> UIImage? { cache.object(forKey: key(id, version, pixels)) }

    /// The photo filling a square `pixels` on a side (its shorter side that long), decoded.
    static func make(_ image: UIImage, _ id: String, version: Int, pixels: Int) async -> UIImage {
        let short = max(1, min(image.size.width * image.scale, image.size.height * image.scale))
        let factor = min(1, CGFloat(pixels) / short)
        let target = CGSize(width: (image.size.width * image.scale * factor).rounded(), height: (image.size.height * image.scale * factor).rounded())
        let small = await image.byPreparingThumbnail(ofSize: target) ?? image
        cache.setObject(small, forKey: key(id, version, pixels))
        return small
    }
}

/// Loads a photo kept as a file, by the file's id. The app's store supplies it; previews and the gallery use none.
struct PhotoLoader {
    /// The photo, or nil while it isn't on this phone (fetching it is the store's business).
    var load: @Sendable (String) async -> UIImage?
    static let none = PhotoLoader { _ in nil }
}

extension EnvironmentValues {
    /// Where pictures that are photos come from.
    @Entry var photoLoader: PhotoLoader = .none
    /// Moves on when photos arrive from the other phones, so a picture waiting for one looks again.
    @Entry var photosVersion: Int = 0
}

/// A person's, animal's or thing's round picture: their photo, their painted face, or their letter on a pastel
/// fill chosen from their id. The letter shows while a photo loads, or if it can't be had.
struct PictureView: View {
    /// The entity's `picture`: a painted face's name, a file's id (a photo), or nothing.
    let picture: String?
    /// Their name, for the letter and VoiceOver.
    let name: String
    /// Their id, which picks the fill.
    let id: String
    var size: PictureSize = .row
    /// A side of its own, in points, fixed at every text size (the family screen's faces, read across a room).
    var fixedSide: CGFloat?

    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.displayScale) private var displayScale
    @Environment(\.photoLoader) private var loader
    @Environment(\.photosVersion) private var photosVersion
    @State private var photo: UIImage?

    /// Its side here: its own, or its size's at this text size.
    private var side: CGFloat { fixedSide ?? size.side(at: typeSize) }

    /// The photo at the size it's shown, already drawn: from the cache at once when it has been shown before (no
    /// letter flashing first), otherwise once `task` has made it.
    private var shownPhoto: UIImage? {
        guard let fileId else { return nil }
        return photo ?? PhotoThumbnails.cached(fileId, version: photosVersion, pixels: pixels)
    }

    /// The photo's side in pixels here.
    private var pixels: Int { Int((side * displayScale).rounded(.up)) }

    /// A file's id is 32 lower-case hex characters; anything else is a face's name.
    private var fileId: String? {
        guard let p = picture, p.count == 32, p.allSatisfy({ $0.isHexDigit && !$0.isUppercase }) else { return nil }
        return p
    }

    var body: some View {
        ZStack {
            if let photo = shownPhoto {
                Image(uiImage: photo).resizable().scaledToFill()
            } else if fileId == nil, let face = picture.flatMap(Faces.named), let image = face.image {
                Image(uiImage: image).resizable().scaledToFill()
            } else if let body = picture.flatMap(BodyStyle.init(picture:)) {
                // A vehicle drawn by its body style, on sand.
                Circle().fill(Palette.fills[5])
                VehicleArt(style: body, onPastel: true).padding(side * 0.1)
            } else {
                Circle().fill(Palette.fill(for: id))
                Text(Self.letter(of: name))
                    // Fixed: the letter fills its circle at every text size, never past it.
                    .font(.custom(OnestWeight.semibold.face, fixedSize: side * 0.42))
                    .foregroundStyle(Palette.fixedInk)
            }
        }
        .frame(width: side, height: side)
        .clipShape(Circle())
        .accessibilityElement()
        .accessibilityLabel(accessibilityText)
        .task(id: "\(picture ?? "")|\(photosVersion)|\(pixels)") {
            guard let fileId else { photo = nil; return }
            if let done = PhotoThumbnails.cached(fileId, version: photosVersion, pixels: pixels) { photo = done; return }
            guard let full = await loader.load(fileId) else { photo = nil; return }
            photo = await PhotoThumbnails.make(full, fileId, version: photosVersion, pixels: pixels)
        }
    }

    private var accessibilityText: String {
        if shownPhoto != nil { return "Photo of \(name)" }
        if let face = picture.flatMap(Faces.named) { return "\(name): \(face.label)" }
        if let body = picture.flatMap(BodyStyle.init(picture:)) { return "\(name): \(body.label.lowercased())" }
        return name
    }

    /// The first letter of a name, skipping a leading "the": "The Honda" is H.
    static func letter(of name: String) -> String {
        let words = name.split(separator: " ")
        let word = words.count > 1 && words[0].lowercased() == "the" ? words[1] : words.first ?? ""
        return word.first.map { String($0).uppercased() } ?? "?"
    }
}

/// The household's picture: the round painting of the lit house, at the right of the toolbar on Today and Home.
struct HouseholdPicture: View {
    var size: CGFloat = 32
    /// In the toolbar: a thin cream ring, so it reads as a button on any ground (a painted house among them).
    var ringed = false
    var body: some View {
        Group {
            if let image = Faces.named(Faces.household)?.image {
                Image(uiImage: image).resizable().scaledToFill()
            } else {
                Palette.night
            }
        }
        .frame(width: size, height: size)
        .clipShape(Circle())
        .overlay {
            if ringed {
                Circle().strokeBorder(Palette.cream, lineWidth: 1.5)
                    .shadow(color: Palette.fixedInk.opacity(0.25), radius: 1.5)
            }
        }
    }
}

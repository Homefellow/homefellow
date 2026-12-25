import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

// A photo picked into a collection goes to every phone in the household, so it's picked as a small proof
// (docs/ffi.md, "Proofs, so phones are enough"): drawn at most 2048 pixels on its long side, written as a JPEG of at
// most 900 KiB (under the core's 1 MiB, so a proof is never refused for its size), turned the right way up, and with
// nothing of the original's metadata (no place, no camera). The original stays on the phone that picked it.
// ImageIO only, so the same code makes proofs on an iPhone, an iPad and a Mac; it also draws the small thumbnails a
// grid of photos shows.

enum PhotosProof {
    /// The longest side of a proof, in pixels.
    static let maxLongSide = 2048
    /// The largest proof written, in bytes: 900 KiB.
    static let maxBytes = 900 * 1024
    /// The JPEG qualities tried, best first, before the photo is drawn smaller.
    static let qualities: [CGFloat] = [0.85, 0.78, 0.7, 0.62, 0.55, 0.48]
    /// Never drawn smaller than this on its long side while trying to fit.
    static let minLongSide = 640

    /// Why a proof couldn't be made.
    enum Failure: Error, Equatable {
        /// Not a photo ImageIO can read, or damaged.
        case unreadable
        /// It couldn't be written as small as a proof must be.
        case tooLarge
        /// The temporary file couldn't be written.
        case unwritable
    }

    /// A proof, written to a temporary file the caller removes once the core has kept it.
    struct Proof: Equatable, Sendable {
        let url: URL
        let bytes: Int
        let width: Int
        let height: Int
        /// When the original was taken, from its own record (`2026-07-04`), if it says.
        let takenOn: String?
    }

    // MARK: Making a proof

    /// A proof of the photo in the file at `url` (JPEG, HEIC, PNG and every other kind ImageIO reads).
    static func make(contentsOf url: URL) throws -> Proof {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary) else {
            throw Failure.unreadable
        }
        return try make(source: source)
    }

    /// A proof of the photo in `data` (as the photo picker hands it over).
    static func make(data: Data) throws -> Proof {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary) else {
            throw Failure.unreadable
        }
        return try make(source: source)
    }

    /// A proof of a photo already drawn.
    static func make(image: CGImage, takenOn: String? = nil) throws -> Proof {
        var side = min(maxLongSide, max(image.width, image.height))
        while true {
            guard let drawn = scaled(image, longSide: side) else { throw Failure.unreadable }
            if let data = fittedJPEG(drawn) { return try write(data, width: drawn.width, height: drawn.height, takenOn: takenOn) }
            guard let next = smaller(side) else { throw Failure.tooLarge }
            side = next
        }
    }

    private static func make(source: CGImageSource) throws -> Proof {
        guard CGImageSourceGetCount(source) > 0 else { throw Failure.unreadable }
        let taken = takenOn(source)
        var side = maxLongSide
        while true {
            // Drawn straight from the file at the size wanted, turned the right way up: a 48-megapixel photo is never
            // decoded whole.
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceShouldCacheImmediately: true,
                kCGImageSourceThumbnailMaxPixelSize: side,
            ]
            guard let thumb = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { throw Failure.unreadable }
            // A photo with see-through parts (a PNG) is laid on white first: a JPEG has none.
            let drawn = hasAlpha(thumb) ? (scaled(thumb, longSide: max(thumb.width, thumb.height)) ?? thumb) : thumb
            if let data = fittedJPEG(drawn) { return try write(data, width: drawn.width, height: drawn.height, takenOn: taken) }
            guard let next = smaller(min(side, max(drawn.width, drawn.height))) else { throw Failure.tooLarge }
            side = next
        }
    }

    /// The next long side to try, four fifths of this one; nil once it would be smaller than `minLongSide`.
    static func smaller(_ side: Int) -> Int? {
        let next = side * 4 / 5
        return next >= minLongSide ? next : nil
    }

    /// The image as a JPEG at the best quality that fits in `maxBytes`, with no metadata; nil when none does.
    static func fittedJPEG(_ image: CGImage) -> Data? {
        for quality in qualities {
            guard let data = jpeg(image, quality: quality) else { return nil }
            if data.count <= maxBytes { return data }
        }
        return nil
    }

    /// The image as a JPEG, sRGB, with no properties but its quality.
    static func jpeg(_ image: CGImage, quality: CGFloat) -> Data? {
        let data = NSMutableData()
        guard let dest = CGImageDestinationCreateWithData(data as CFMutableData, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(dest, image, [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary)
        guard CGImageDestinationFinalize(dest) else { return nil }
        return data as Data
    }

    /// The image drawn with its long side `longSide` pixels (never larger than it is), in sRGB.
    static func scaled(_ image: CGImage, longSide: Int) -> CGImage? {
        let long = max(image.width, image.height)
        guard long > 0 else { return nil }
        let factor = min(1, Double(longSide) / Double(long))
        let w = max(1, Int((Double(image.width) * factor).rounded()))
        let h = max(1, Int((Double(image.height) * factor).rounded()))
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                      bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return nil }
        context.interpolationQuality = .high
        context.setFillColor(CGColor(gray: 1, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: w, height: h))
        context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        return context.makeImage()
    }

    /// Whether the image has see-through parts.
    static func hasAlpha(_ image: CGImage) -> Bool {
        switch image.alphaInfo {
        case .none, .noneSkipFirst, .noneSkipLast: false
        default: true
        }
    }

    private static func write(_ data: Data, width: Int, height: Int, takenOn: String?) throws -> Proof {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("photo-proof-\(UUID().uuidString).jpg")
        do {
            try data.write(to: url, options: .atomic)
        } catch {
            throw Failure.unwritable
        }
        return Proof(url: url, bytes: data.count, width: width, height: height, takenOn: takenOn)
    }

    // MARK: When it was taken

    /// The day the photo was taken, from its own record (`DateTimeOriginal`, else `DateTimeDigitized`), as
    /// `2026-07-04`; nil when it doesn't say.
    static func takenOn(_ source: CGImageSource) -> String? {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let exif = properties[kCGImagePropertyExifDictionary] as? [CFString: Any] else { return nil }
        let text = (exif[kCGImagePropertyExifDateTimeOriginal] as? String) ?? (exif[kCGImagePropertyExifDateTimeDigitized] as? String)
        return text.flatMap(day(fromExif:))
    }

    /// `2026:07:04 15:22:01` as `2026-07-04`; nil for anything else (a camera with no clock writes zeros).
    static func day(fromExif text: String) -> String? {
        let parts = text.prefix(10).split(separator: ":").map(String.init)
        guard parts.count == 3, parts.allSatisfy({ !$0.isEmpty && $0.allSatisfy(\.isNumber) }),
              let y = Int(parts[0]), let m = Int(parts[1]), let d = Int(parts[2]),
              (1900...2999).contains(y), Day(year: y, month: m, day: d) != nil else { return nil }
        return String(format: "%04d-%02d-%02d", y, m, d)
    }

    // MARK: Thumbnails

    /// The photo in the file at `url` drawn with its long side at most `pixels`, turned the right way up; nil when it
    /// can't be read.
    static func thumbnail(contentsOf url: URL, pixels: Int) -> CGImage? {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: max(16, pixels),
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }
}

/// A thumbnail kept in the store's cache (NSCache keeps objects).
final class PhotoThumb: @unchecked Sendable {
    let image: CGImage
    init(_ image: CGImage) { self.image = image }
}

/// A photo someone chose to pick: a file (a Mac's open panel, a drop, the Files app) or the bytes the photo picker
/// handed over.
enum PhotoInput: Sendable {
    case file(URL)
    case data(Data)

    /// Its proof, or nil when it isn't a photo that can be read. Reads a file someone chose through its security
    /// scope.
    func proof() -> PhotosProof.Proof? {
        switch self {
        case .file(let url):
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            return try? PhotosProof.make(contentsOf: url)
        case .data(let data):
            return try? PhotosProof.make(data: data)
        }
    }

    /// Whether a file looks like a photo by its name (`.jpg`, `.heic`, `.png`…), for a drop.
    static func isPhoto(_ url: URL) -> Bool {
        guard let type = UTType(filenameExtension: url.pathExtension.lowercased()) else { return false }
        return type.conforms(to: .image)
    }
}

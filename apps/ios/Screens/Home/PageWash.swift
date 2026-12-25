import CoreImage
import SwiftUI

// A page's wash (docs/app.md section 15 and "Palette"): the page's own picture, blurred and spread softly behind its
// top, so each page has its colour. The blur is made once per picture, off the main thread, from a copy 48 pixels
// across, and kept: the screen only ever draws a small finished image stretched, never a live blur. A letter, a
// drawn car or something at home's symbol has no photo: its pastel stands in, as a soft glow from the top left.

enum PageWashMaker {
    private static let cache: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 60
        return c
    }()
    private static let context = CIContext(options: [.useSoftwareRenderer: false, .cacheIntermediates: false])

    static func cached(_ key: String) -> UIImage? { cache.object(forKey: key as NSString) }

    /// The wash for a picture: shrunk, blurred and a little more saturated, as a small image.
    static func make(_ image: UIImage, key: String) async -> UIImage? {
        if let done = cached(key) { return done }
        let made: UIImage? = await Task.detached(priority: .userInitiated) {
            let side: CGFloat = 48
            let format = UIGraphicsImageRendererFormat()
            format.scale = 1
            let small = UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: format).image { _ in
                let s = image.size
                let k = max(side / max(s.width, 1), side / max(s.height, 1))
                let w = s.width * k, h = s.height * k
                image.draw(in: CGRect(x: (side - w) / 2, y: (side - h) / 2, width: w, height: h))
            }
            guard let input = CIImage(image: small) else { return nil }
            let blurred = input.clampedToExtent()
                .applyingGaussianBlur(sigma: 5)
                .applyingFilter("CIColorControls", parameters: [kCIInputSaturationKey: 1.35])
                .cropped(to: input.extent)
            guard let cg = context.createCGImage(blurred, from: input.extent) else { return nil }
            return UIImage(cgImage: cg)
        }.value
        if let made { cache.setObject(made, forKey: key as NSString) }
        return made
    }
}

struct PageWash: View {
    let picture: String?
    let id: String
    /// Something at home with no picture: its symbol's pastel.
    var gone = false
    @Environment(\.photoLoader) private var loader
    @Environment(\.photosVersion) private var photosVersion
    @Environment(\.colorScheme) private var scheme
    @State private var image: UIImage?

    private var key: String { "\(picture ?? "")|\(photosVersion)" }

    /// A file's id is 32 lower-case hex characters; anything else is a face's or a drawing's name.
    private var fileId: String? {
        guard let p = picture, p.count == 32, p.allSatisfy({ $0.isHexDigit && !$0.isUppercase }) else { return nil }
        return p
    }

    private var pastel: Color {
        if picture.flatMap(BodyStyle.init(picture:)) != nil { return Palette.fills[5] }
        return Palette.fill(for: id)
    }

    var body: some View {
        ZStack {
            if let shown = image ?? PageWashMaker.cached(key) {
                Image(uiImage: shown)
                    .resizable()
                    .interpolation(.medium)
                    .scaledToFill()
                    .scaleEffect(1.7, anchor: .center)
                    // In dark a soft glow over the navy (screened, fainter and less saturated), never a muddy brown
                    // or mauve laid on it.
                    .saturation(scheme == .dark ? 0.45 : 1)
                    .opacity(scheme == .dark ? 0.24 : 0.58)
                    .blendMode(scheme == .dark ? .screen : .normal)
            } else if fileId == nil, picture.flatMap(Faces.named) == nil {
                RadialGradient(colors: [pastel, pastel.opacity(0)], center: UnitPoint(x: 0.2, y: 0.2), startRadius: 0, endRadius: 420)
                    .opacity(scheme == .dark ? 0.3 : 0.8)
            }
        }
        .saturation(gone ? 0.25 : 1)
        .frame(maxWidth: .infinity)
        .frame(height: 420)
        .clipped()
        .mask(LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: 0.55), .init(color: .clear, location: 1)],
                             startPoint: .top, endPoint: .bottom))
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .task(id: key) {
            if let done = PageWashMaker.cached(key) { image = done; return }
            let source: UIImage?
            if let fileId {
                source = await loader.load(fileId)
            } else {
                source = picture.flatMap(Faces.named)?.image
            }
            guard let source else { image = nil; return }
            image = await PageWashMaker.make(source, key: key)
        }
    }
}

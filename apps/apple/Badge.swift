// Mark only the generated AppIcon PNGs. Run by channel.py on the build Mac.
import AppKit
import ImageIO

let development = CommandLine.arguments[1] == "development"
let title = development ? "DEV" : "NIGHTLY"
let catalog = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
let icons = try FileManager.default.contentsOfDirectory(at: catalog, includingPropertiesForKeys: nil)
    .filter { $0.pathExtension == "png" }
precondition(!icons.isEmpty)

for icon in icons {
    let original = try Data(contentsOf: icon)
    guard let source = NSBitmapImageRep(data: original) else { fatalError("Unreadable icon") }
    let size = source.pixelsWide
    let mac = icon.lastPathComponent.hasPrefix("icon_")
    let alpha: CGImageAlphaInfo = mac ? .premultipliedLast : .noneSkipLast
    guard let context = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: alpha.rawValue) else {
        throw CocoaError(.coderInvalidValue)
    }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
    let scale = CGFloat(size) / 1024
    context.scaleBy(x: scale, y: scale)
    source.draw(in: NSRect(x: 0, y: 0, width: 1024, height: 1024))
    let ink = NSColor(srgbRed: 0.10, green: 0.13, blue: 0.31, alpha: 1)
    let band = NSRect(x: 152, y: mac ? 125 : 65, width: 720, height: 158)
    let color = development ? NSColor(srgbRed: 0.34, green: 0.94, blue: 0.83, alpha: 1)
                            : NSColor(srgbRed: 1, green: 0.76, blue: 0.30, alpha: 1)
    (icon.lastPathComponent.contains("tinted") ? NSColor.white : color).setFill()
    NSBezierPath(roundedRect: band, xRadius: 79, yRadius: 79).fill()
    let label = NSAttributedString(string: title, attributes: [
        .font: NSFont.systemFont(ofSize: 126, weight: .heavy), .foregroundColor: ink,
    ])
    label.draw(at: NSPoint(x: band.midX - label.size().width / 2, y: band.midY - label.size().height / 2))
    NSGraphicsContext.restoreGraphicsState()
    let png = NSMutableData()
    guard let image = context.makeImage(),
          let output = CGImageDestinationCreateWithData(png, "public.png" as CFString, 1, nil) else {
        throw CocoaError(.coderInvalidValue)
    }
    CGImageDestinationAddImage(output, image, nil)
    guard CGImageDestinationFinalize(output) else { throw CocoaError(.fileWriteUnknown) }
    try png.write(to: icon, options: .atomic)
}

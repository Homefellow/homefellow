import Foundation
#if canImport(UIKit)
import UIKit
typealias PlatformImage = UIImage
#elseif canImport(AppKit)
import AppKit
typealias PlatformImage = NSImage
#endif

// Small platform shims so `apps/ios/Core` compiles cleanly on both iOS/iPadOS (UIKit) and macOS (AppKit)
// without pulling any iOS UI screens or design types into the shared core layer.

enum PlatformDevice {
    /// Human-readable device kind ("iPhone", "iPad", or "Mac") for default device naming.
    @MainActor
    static var modelName: String {
        #if canImport(UIKit)
        UIDevice.current.model
        #elseif os(macOS)
        "Mac"
        #else
        "Device"
        #endif
    }
}

extension PlatformDevice {
    /// The device's own word for sentences ("This iPad was removed…", "Not enough room on this iPhone…"): "iPhone"
    /// or "iPad" on iOS and iPadOS, "Mac" on a Mac. Unlike `modelName` it can be read from any thread, so plain
    /// word functions and constants can use it: it asks the system's model identifier (the simulated one in the
    /// simulator) rather than UIDevice. Added beside `modelName`, which stays as it is.
    static let word: String = {
        #if os(macOS)
        return "Mac"
        #else
        return word(forModel: ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] ?? machine())
        #endif
    }()

    /// Where an iPhone's sentence says "this phone" (the guide's word): "phone" on an iPhone, the device's own word
    /// ("iPad", "Mac") elsewhere.
    static var phoneWord: String { phoneWord(for: word) }
    static func phoneWord(for word: String) -> String { word == "iPhone" ? "phone" : word }

    /// Where an iPhone's sentence says "this one" after naming a phone: "this one" on an iPhone, "this iPad" or
    /// "this Mac" elsewhere, so the sentence never calls an iPad a phone.
    static func thisOne(for word: String) -> String { word == "iPhone" ? "this one" : "this \(word)" }

    /// "iPad" for an iPad's model identifier ("iPad13,4"), otherwise "iPhone".
    static func word(forModel model: String) -> String { model.hasPrefix("iPad") ? "iPad" : "iPhone" }

    /// The kind of device the core is told this one is (`device_type` on start, join, recover and side-by-side
    /// join, and `set_device_type`): "tablet" on an iPad, "phone" on an iPhone, "computer" on a Mac.
    static let coreDeviceType: String = {
        #if os(macOS)
        return "computer"
        #else
        return coreDeviceType(forWord: word)
        #endif
    }()

    /// "tablet" for "iPad", "computer" for "Mac", otherwise "phone".
    static func coreDeviceType(forWord word: String) -> String {
        switch word {
        case "iPad": return "tablet"
        case "Mac": return "computer"
        default: return "phone"
        }
    }

    /// Whether this device should say its kind now: it belongs, and its own row in `devices` reads `unknown` (it
    /// joined before devices said their kind). An older core that sends no kind is left alone.
    static func needsToSayType(_ devices: [DeviceInfo]) -> Bool {
        devices.first(where: \.thisDevice)?.deviceType == "unknown"
    }

    private static func machine() -> String {
        var info = utsname()
        uname(&info)
        return withUnsafeBytes(of: &info.machine) { raw in
            String(decoding: raw.prefix { $0 != 0 }, as: UTF8.self)
        }
    }
}

enum PlatformApp {
    @MainActor
    static var isActive: Bool {
        #if canImport(UIKit)
        UIApplication.shared.applicationState == .active
        #elseif canImport(AppKit)
        NSApplication.shared.isActive
        #else
        true
        #endif
    }

    static var didBecomeActiveNotification: Notification.Name {
        #if canImport(UIKit)
        UIApplication.didBecomeActiveNotification
        #elseif canImport(AppKit)
        NSApplication.didBecomeActiveNotification
        #else
        Notification.Name("org.homefellow.didBecomeActive")
        #endif
    }

    static var didEnterBackgroundNotification: Notification.Name {
        #if canImport(UIKit)
        UIApplication.didEnterBackgroundNotification
        #elseif canImport(AppKit)
        NSApplication.didResignActiveNotification
        #else
        Notification.Name("org.homefellow.didEnterBackground")
        #endif
    }
}

#if canImport(UIKit) || canImport(AppKit)
extension PlatformImage {
    func draftJPEG() -> Data? {
        #if canImport(UIKit)
        return jpegData(compressionQuality: 0.85)
        #elseif canImport(AppKit)
        guard let tiff = tiffRepresentation, let bitmap = NSBitmapImageRep(data: tiff) else { return nil }
        return bitmap.representation(using: .jpeg, properties: [.compressionFactor: 0.85])
        #endif
    }

    static func loadFromFile(_ path: String) -> PlatformImage? {
        #if canImport(UIKit)
        UIImage(contentsOfFile: path)
        #elseif canImport(AppKit)
        NSImage(contentsOfFile: path)
        #endif
    }
}
#endif

/// Core-owned wording helpers used by `NearConversation` and `Backups`, kept here so `Core/` never depends
/// upward on iOS `Screens/` types.
enum PlatformWords {
    static let couldntLoad = "This device couldn't take your home in. Try again."
    static let notAddable = "That device can't be added from here. Try again side by side."
    static let iCloudFolder = "iCloud Drive, Homefellow"

    /// "Sam's", "The Riveras'".
    static func possessive(_ name: String) -> String {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.lowercased().hasSuffix("s") ? trimmed + "'" : trimmed + "'s"
    }

    /// "481205" as "481 205".
    static func digits(_ code: String) -> String {
        let d = code.filter(\.isNumber)
        guard d.count == 6 else { return code }
        return "\(d.prefix(3)) \(d.suffix(3))"
    }
}

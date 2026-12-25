import AppKit
import CoreImage.CIFilterBuiltins
import SwiftUI

// Shared paintings, illustrated faces, household photos (NSImage), QR rendering, and pure calendar grid math.

enum MacAssets {
    /// A bundled painting or face (a JPEG) by resource name, without its `.jpg`. Read once and kept: a painting is
    /// drawn again at every keystroke beside it (setup's house, in several layers), and never read again for it.
    static func bundledImage(named name: String) -> NSImage? {
        if let kept = bundled.object(forKey: name as NSString) { return kept }
        guard let url = Bundle.main.url(forResource: name, withExtension: "jpg"), let image = NSImage(contentsOf: url) else { return nil }
        bundled.setObject(image, forKey: name as NSString)
        return image
    }

    private static let bundled = NSCache<NSString, NSImage>()

    /// The painting for an hour (0 to 23) in the household's zone (docs/app.md, "The paintings").
    static func bannerPainting(hour: Int) -> String {
        switch hour {
        case 5..<10: "hero-plate"
        case 10..<13: "plate-day"
        case 13..<17: "plate-midday"
        case 17..<21: "golden-plate"
        default: "plate-night"
        }
    }
}

/// Someone's round picture: a household photo (from `HomeStore.photoImage`), a painted face, or their letter.
///
/// Someone with a colour of their own (a person, an animal) has their letter in one family of that colour: the
/// letter in it, on a soft wash of it, with a quiet edge of it, so the letter, its ground and any ring round it are
/// one colour and never two that fight (a sage ground inside a blue ring). A ring (`ring`, a child's own colour, a
/// chosen filter) round a letter is that edge at full strength. Round a photo or a painted face the ring is set a
/// hair off the picture by a thin band of the card's white, as a medallion's frame is, rather than drawn hard on it.
///
/// What has no colour of its own (a car, something at home, someone who helps, a household in the address book)
/// keeps its letter in ink on one of the six pastel fills, chosen from its id so it is the same on every device
/// (docs/app.md, "A person or animal without a picture").
struct MacAvatarView: View {
    let store: HomeStore
    /// Their id: what the pastel fill is chosen from, and whose colour is looked up.
    let id: String
    let name: String
    let picture: String?
    /// The ring round a child's face, in their own colour.
    var ring: Color? = nil
    var size: CGFloat = 32
    /// Something at home with no picture of its own: its kind's symbol, as the adding sheet's tile shows it.
    var symbol: String? = nil
    /// Whether it's an animal: one with no picture shows a paw in its colour rather than a letter. Nil: as the
    /// household says (setup's page, whose pets the household doesn't hold yet, says so itself).
    var animal: Bool? = nil

    @State private var loadedPhoto: NSImage?
    @Environment(\.colorScheme) private var scheme

    /// Their own colour: the ring's when one is given, else the one the household gave them.
    private var own: Color? {
        if let ring { return ring }
        return store.entity(id)?.colour.map { MacPalette.person($0) }
    }

    var body: some View {
        Group {
            if let image = resolvedImage {
                Image(nsImage: image)
                    .resizable()
                    .scaledToFill()
                    .frame(width: size, height: size)
                    .clipShape(Circle())
                    .overlay { frame(pictured: true) }
            } else if let body = picture.flatMap(BodyStyle.init(picture:)) {
                // A car or bike's drawing, by its body style, as every device draws it.
                ZStack {
                    Circle().fill(MacPalette.fill(for: id))
                    VehicleArt(style: body, onPastel: true).padding(size * 0.1)
                }
                .clipShape(Circle())
                .overlay { frame(pictured: true) }
            } else if let symbol {
                ZStack {
                    Circle().fill(MacPalette.fill(for: id))
                    Image(systemName: symbol)
                        .font(.system(size: size * 0.5, weight: .medium))
                        .foregroundStyle(MacPalette.fixedInk)
                }
                .clipShape(Circle())
                .overlay { frame(pictured: true) }
            } else if let own {
                let ink = MacAvatarLook.initialInk(own, dark: scheme == .dark)
                ZStack {
                    Circle().fill(MacPalette.row)
                    Circle().fill(own.opacity(MacAvatarLook.wash(dark: scheme == .dark)))
                    if MacAvatarLook.showsPaw(animal: animal ?? (store.entity(id)?.entityType == .animal), picture: picture) {
                        Image(systemName: "pawprint.fill")
                            .font(.system(size: size * 0.42, weight: .semibold))
                            .foregroundStyle(ink)
                    } else {
                        Text(Self.letter(of: name))
                            .font(.custom("Onest-SemiBold", size: size * 0.44))
                            .foregroundStyle(ink)
                    }
                }
                .clipShape(Circle())
                .overlay(Circle().strokeBorder(own.opacity(ring == nil ? MacAvatarLook.edge : 1), lineWidth: ring == nil ? MacAvatarLook.edgeWidth(size) : MacAvatarLook.ringWidth(size)))
            } else {
                ZStack {
                    Circle().fill(MacPalette.fill(for: id))
                    Text(Self.letter(of: name))
                        .font(.custom("Onest-SemiBold", size: size * 0.44))
                        .foregroundStyle(MacPalette.fixedInk)
                }
                .clipShape(Circle())
                .overlay(Circle().strokeBorder(MacPalette.hairline, lineWidth: 0.5))
            }
        }
        .frame(width: size, height: size)
        .task(id: "\(picture ?? "")-\(store.photosVersion)") {
            guard let picture, isFileID(picture) else {
                loadedPhoto = nil
                return
            }
            loadedPhoto = await store.photoImage(picture)
        }
    }

    /// Round a picture: with a ring, a thin band of the card's white and the ring outside it; with none, a hairline.
    @ViewBuilder
    private func frame(pictured: Bool) -> some View {
        if let ring {
            let width = MacAvatarLook.ringWidth(size), gap = MacAvatarLook.gapWidth(size)
            Circle().strokeBorder(MacPalette.row, lineWidth: width + gap)
            Circle().strokeBorder(ring, lineWidth: width)
        } else {
            Circle().strokeBorder(MacPalette.hairline, lineWidth: 0.5)
        }
    }

    private var resolvedImage: NSImage? {
        if let loadedPhoto { return loadedPhoto }
        if let picture, !isFileID(picture) {
            return MacAssets.bundledImage(named: picture)
        }
        return nil
    }

    /// The first letter of a name, skipping a leading "the": "The Honda" is H (Faces.swift on the iPhone).
    static func letter(of name: String) -> String {
        let words = name.split(separator: " ")
        let word = words.count > 1 && words[0].lowercased() == "the" ? words[1] : words.first ?? ""
        return word.first.map { String($0).uppercased() } ?? "?"
    }

    /// The symbol for a kind of thing at home, as its tile shows it; a house for something else.
    static func applianceSymbol(_ kind: String?) -> String {
        guard let kind, kind != "other", let k = ApplianceKinds.all.first(where: { $0.id == kind }) else { return "house" }
        return k.symbol
    }

    /// Core file IDs are 32 lowercase hex characters; bundled faces look like `person-01`, `animal-01`.
    private func isFileID(_ s: String) -> Bool {
        s.count == 32 && s.allSatisfy { $0.isHexDigit }
    }
}

/// A face's measures, by its size: a chip's 18 to 28 pt, a card's 32 to 44, a portrait's 76.
enum MacAvatarLook {
    /// The wash of their colour under their letter: light enough for the letter in that colour to read at 18 pt.
    static func wash(dark: Bool) -> Double { dark ? 0.28 : 0.18 }
    /// Keep the hue, with enough contrast on its wash even at chip size.
    /// Resolve the same sRGB mix the Mac browser uses for an initial.
    static func initialInk(_ colour: Color, dark: Bool) -> Color {
        var environment = EnvironmentValues()
        environment.colorScheme = dark ? .dark : .light
        let resolved = colour.resolve(in: environment)
        func ink(_ value: Float) -> Double {
            dark ? Double(value) * 0.62 + 0.38 : Double(value) * 0.70
        }
        return Color(.sRGB, red: ink(resolved.red), green: ink(resolved.green), blue: ink(resolved.blue))
    }

    /// The quiet edge of their colour round their letter.
    static let edge = 0.45
    /// An animal with no picture shows a paw in its colour, where a person shows their letter.
    static func showsPaw(animal: Bool, picture: String?) -> Bool { animal && picture == nil }
    static func edgeWidth(_ size: CGFloat) -> CGFloat { size >= 60 ? 1.5 : 1 }
    /// A ring round a face, and the band of white between it and a picture.
    static func ringWidth(_ size: CGFloat) -> CGFloat { size >= 60 ? 2.5 : size >= 26 ? 2 : 1.5 }
    static func gapWidth(_ size: CGFloat) -> CGFloat { size >= 60 ? 2 : size >= 26 ? 1.5 : 1 }
}

/// Crisp, un-interpolated QR code rendered with CoreImage for Side-by-Side (`hfnear2:`) and Invite links.
struct MacQRCodeView: View {
    let text: String
    var size: CGFloat = 200

    var body: some View {
        if let image = Self.render(text) {
            Image(nsImage: image)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .frame(width: size, height: size)
                .padding(MacSpace.s)
                .background(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .fill(Color.white)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .strokeBorder(MacPalette.hairline, lineWidth: 1)
                )
        } else {
            RoundedRectangle(cornerRadius: 12)
                .fill(MacPalette.paper)
                .frame(width: size, height: size)
                .overlay {
                    Text("The code couldn't be drawn.")
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
        }
    }

    /// The card's whole side: the code and its white margin.
    static func cardSide(_ size: CGFloat) -> CGFloat { size + 2 * MacSpace.s }

    private static func render(_ string: String) -> NSImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(string.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let scaled = output.transformed(by: CGAffineTransform(scaleX: 10, y: 10))
        let context = CIContext()
        guard let cgImage = context.createCGImage(scaled, from: scaled.extent) else { return nil }
        return NSImage(cgImage: cgImage, size: NSSize(width: scaled.extent.width, height: scaled.extent.height))
    }
}

/// A code's place while it's being made (a moment, on a Mac never a spinner): the same white card at the code's
/// size, with the code's symbol in it, faint and breathing, so the card is plainly where the code will be.
struct MacQRCodeWaiting: View {
    var size: CGFloat = 200
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var breathing = false

    var body: some View {
        RoundedRectangle(cornerRadius: 12, style: .continuous)
            .fill(Color.white)
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
            .overlay {
                Image(systemName: "qrcode")
                    .font(.system(size: size * 0.42, weight: .ultraLight))
                    .foregroundStyle(MacPalette.fixedInk.opacity(breathing ? 0.10 : 0.18))
                    .accessibilityHidden(true)
            }
            .frame(width: MacQRCodeView.cardSide(size), height: MacQRCodeView.cardSide(size))
            .onAppear {
                guard !reduceMotion else { return }
                withAnimation(.easeInOut(duration: 1.2).repeatForever(autoreverses: true)) { breathing = true }
            }
    }
}

/// Pure calendar grid math shared by `MacCalendarView` and verified by `HomefellowMacTests`.
enum MacCalendarMath {
    /// Returns the first day of the week holding `day`, respecting `"sunday"` or `"monday"` (default Monday).
    static func weekStart(for day: Day, weekStarts: String?) -> Day {
        let sundayFirst = weekStarts?.lowercased() == "sunday"
        let weekday = day.weekday // 1 = Sun ... 7 = Sat
        let offset = sundayFirst ? (weekday - 1) : ((weekday + 5) % 7)
        return day.adding(days: -offset)
    }

    /// Seven consecutive days starting at `weekStart(for:weekStarts:)`.
    static func weekDays(around day: Day, weekStarts: String?) -> [Day] {
        let start = weekStart(for: day, weekStarts: weekStarts)
        return (0..<7).map { start.adding(days: $0) }
    }

    /// Short weekday headers aligned to `weekStarts`.
    static func weekdayHeaders(weekStarts: String?) -> [String] {
        if weekStarts?.lowercased() == "sunday" {
            return ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        }
        return ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    }

    /// Full 5- or 6-week grid (35 or 42 days) covering the month of `anchor`.
    static func monthGrid(year: Int, month: Int, weekStarts: String?) -> [Day] {
        guard let firstOfMonth = Day(year: year, month: month, day: 1) else { return [] }
        let gridStart = weekStart(for: firstOfMonth, weekStarts: weekStarts)
        let nextMonthYear = month == 12 ? year + 1 : year
        let nextMonth = month == 12 ? 1 : month + 1
        let lastOfMonth = (Day(year: nextMonthYear, month: nextMonth, day: 1) ?? firstOfMonth).adding(days: -1)
        let lastWeekEnd = weekStart(for: lastOfMonth, weekStarts: weekStarts).adding(days: 6)
        var days: [Day] = []
        var cursor = gridStart
        while cursor <= lastWeekEnd && days.count < 42 {
            days.append(cursor)
            cursor = cursor.adding(days: 1)
        }
        return days
    }

    /// Shifts `(year, month)` by `delta` months.
    static func shiftMonth(year: Int, month: Int, by delta: Int) -> (year: Int, month: Int) {
        let total = year * 12 + (month - 1) + delta
        let newYear = total / 12
        let newMonth = (total % 12) + 1
        return (newYear, newMonth)
    }

    /// Month & year title ("November 2026").
    static func monthTitle(year: Int, month: Int) -> String {
        guard let d = Day(year: year, month: month, day: 1) else { return "\(year)-\(month)" }
        return Formatters.shared.formatter("yMMMM", zone: .gmt).string(from: d.start(in: .gmt))
    }

    /// Human-readable chore schedule bitmask (Mon=1 ... Sun=64).
    static func choreDaysLabel(_ mask: Int) -> String {
        if mask == 127 { return "Every day" }
        if mask == 31 { return "Weekdays" }
        if mask == 96 { return "Weekends" }
        let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        let picked = (0..<7).compactMap { (mask & (1 << $0)) != 0 ? names[$0] : nil }
        return picked.isEmpty ? "No days" : picked.joined(separator: ", ")
    }
}

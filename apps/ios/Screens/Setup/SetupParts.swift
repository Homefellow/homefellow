import Network
import Observation
import LinkPresentation
import SwiftUI
import UIKit

// Pieces setup and Settings share: whether there's a connection (so what needs one says so at its button before it's
// tapped), a picture on the cast page (a photo kept on the phone until the household starts), choices that are taps,
// and the strip at the foot of the cast page.

/// Whether this phone has a way to the internet now. Only for saying so at a button; the core's refusal decides.
@MainActor
@Observable
final class Connectivity {
    static let shared = Connectivity()
    private(set) var online = true
    @ObservationIgnored private let monitor = NWPathMonitor()

    private init() {
        monitor.pathUpdateHandler = { path in
            let up = path.status == .satisfied
            Task { @MainActor in Connectivity.shared.online = up }
        }
        monitor.start(queue: DispatchQueue(label: "org.homefellow.app.connectivity"))
    }
}

/// A picture on the cast page: a photo setup is keeping, a painted face, or the letter.
struct CastPicture: View {
    let member: CastMember
    var size: PictureSize = .setup

    var body: some View {
        if case .photo(let file) = member.picture, let image = UIImage(contentsOfFile: SetupDraft.photoFolder.appendingPathComponent(file).path) {
            Image(uiImage: image)
                .resizable()
                .scaledToFill()
                .frame(width: size.rawValue, height: size.rawValue)
                .clipShape(Circle())
                .accessibilityLabel("Photo of \(member.name)")
        } else {
            PictureView(picture: member.picture.faceName, name: member.name, id: member.id, size: size)
        }
    }
}

/// A choice that's a tap ("A grown-up", "Dog"): bordered in ink; the one already said is filled in ink. One tap is
/// the whole answer; there's no Answer button.
struct TapChoice: View {
    let title: String
    var chosen = false
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            Text(title)
                .font(.onest(17, .medium, follows: .body))
                .foregroundStyle(chosen ? Palette.sheet : Palette.ink)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, Space.m)
                .frame(minHeight: Space.tapTarget)
                .background(chosen ? Palette.ink : Palette.row, in: Capsule())
                .overlay(Capsule().strokeBorder(Palette.ink.opacity(chosen ? 0 : 0.35), lineWidth: 1))
                .contentShape(Capsule())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// Taps laid out in rows that wrap, as many to a row as fit.
struct WrapLayout: Layout {
    var spacing: CGFloat = Space.xs

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0, widest: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if x > 0, x + size.width > width {
                y += row + spacing
                x = 0
                row = 0
            }
            x += size.width + spacing
            row = max(row, size.height)
            widest = max(widest, x - spacing)
        }
        return CGSize(width: proposal.width ?? widest, height: y + row)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, row: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
            if x > bounds.minX, x + size.width > bounds.maxX {
                y += row + spacing
                x = bounds.minX
                row = 0
            }
            s.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: min(size.width, bounds.width), height: size.height))
            x += size.width + spacing
            row = max(row, size.height)
        }
    }
}

/// The share sheet, with word of whether something was sent: Send a link moves on once the link has gone, and Save
/// or print once the words have been saved somewhere.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]
    var finished: (Bool) -> Void = { _ in }
    /// The same, with what was done: `.copyToPasteboard` for Copy.
    var finishedWith: ((Bool, UIActivity.ActivityType?) -> Void)?

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let c = UIActivityViewController(activityItems: items, applicationActivities: nil)
        c.completionWithItemsHandler = { type, completed, _, _ in
            if let finishedWith { finishedWith(completed, type) } else { finished(completed) }
        }
        return c
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

/// Opens Homefellow's page in the Settings app.
@MainActor
func openSettingsApp() {
    if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
}

/// Content laid out as it is (its main button at the foot) where it fits, and scrolling where it doesn't: at the
/// largest text sizes a medium sheet's words wrap and scroll rather than being cut off.
struct FitsOrScrolls<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        ViewThatFits(in: .vertical) {
            content
            ScrollView { content }.scrollBounceBehavior(.basedOnSize)
        }
    }
}

extension View {
    /// The navigation bar over setup's band of night: the night itself, so the clock and Back read light on it.
    func nightBand() -> some View {
        toolbarBackground(Palette.night, for: .navigationBar)
            .toolbarBackground(.visible, for: .navigationBar)
            .toolbarColorScheme(.dark, for: .navigationBar)
            .navigationBarTitleDisplayMode(.inline)
    }
}

/// Setup's band: a painting's sky and the top of its roof with the lit attic window, under the stars of the night
/// (docs/app.md section 2). The painting is as wide as the band, or wider to reach its foot, cut so the attic
/// window sits just above the band's foot, the house's middle about 62% across.
struct SkyBand: View {
    let painting: Painting
    /// Where the band's foot falls in the painting: just under the attic window.
    static let footInPainting: CGFloat = 0.52

    var body: some View {
        GeometryReader { geo in
            if let image = painting.image {
                let aspect = image.size.width / max(image.size.height, 1)
                let height = max(geo.size.width / aspect, geo.size.height / Self.footInPainting)
                let width = height * aspect
                let ideal = geo.size.width * Painting.houseOnPhone - width * Painting.houseInPainting
                Image(uiImage: image)
                    .resizable()
                    .frame(width: width, height: height)
                    .offset(x: min(0, max(geo.size.width - width, ideal)), y: geo.size.height - Self.footInPainting * height)
            }
        }
        .clipped()
        .background(painting.sky)
        .accessibilityHidden(true)
    }
}


/// A sheet's words and buttons, the same in every sheet setup and Today open (Connect your calendars, Invite, Your
/// recovery code): the heading in Title, 8 pt, its lines, 24 pt, the main button, 12 pt, the quiet buttons.
struct SheetWords<Lines: View, Main: View, Quiet: View>: View {
    let heading: String
    @ViewBuilder var lines: Lines
    @ViewBuilder var main: Main
    @ViewBuilder var quiet: Quiet

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // The shared sheet heading (Design's), then the lines in its spacing.
            SheetHeading(title: heading)
            VStack(alignment: .leading, spacing: Space.xs) { lines }
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, Space.xs)
            main.padding(.top, SheetHeading.toMainButton)
            VStack(spacing: Space.xxs) { quiet }.padding(.top, SheetHeading.betweenButtons)
        }
        .sideMargins()
        .padding(.top, Space.l)
        .padding(.bottom, Space.s)
    }
}

/// The invite as the share sheet shows it: the link, with a preview titled "Join the Hartleys on Homefellow" and the
/// lit house (the launch image in the asset catalog) as its picture, not a blank grid and a bare link.
final class InviteShareItem: NSObject, UIActivityItemSource {
    let url: URL
    let title: String

    init(url: URL, title: String) {
        self.url = url
        self.title = title
    }

    func activityViewControllerPlaceholderItem(_ controller: UIActivityViewController) -> Any { url }

    func activityViewController(_ controller: UIActivityViewController, itemForActivityType type: UIActivity.ActivityType?) -> Any? {
        // Messages and Mail get the words with the link; Copy gets the link alone, so it pastes cleanly.
        type == .copyToPasteboard ? url : "\(title)\n\(url.absoluteString)"
    }

    func activityViewController(_ controller: UIActivityViewController, subjectForActivityType type: UIActivity.ActivityType?) -> String { title }

    func activityViewControllerLinkMetadata(_ controller: UIActivityViewController) -> LPLinkMetadata? {
        let m = LPLinkMetadata()
        m.title = title
        m.originalURL = url
        m.url = url
        if let icon = UIImage(named: "ShareIcon") {
            m.iconProvider = NSItemProvider(object: icon)
            m.imageProvider = NSItemProvider(object: icon)
        }
        return m
    }
}

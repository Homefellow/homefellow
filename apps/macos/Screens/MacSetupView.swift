import AppKit
import SwiftUI

// Before there's a household, on a Mac (docs/app.md sections 1 to 7 and "Recovering" in 21; ADR 006 section 5,
// "Lights on"): one window, the night painting in a column at the left and the cream page beside it, four screens
// with one job each. Every screen is one page (`MacSetupPage`): the painting is only ever the painting (nothing is
// written on its sky), and the page says its own name in Gloock in one spot, then what it holds on one measure, then
// one strip at its foot. Welcome: the house, the household's name and the three ways in (Start a household, I have an
// invite, Use a recovery code). Who lives here: Grown-ups, Children and Pets in rows, the row someone is added to
// saying who they are, and a window of the house lighting for each. Your week: the calendars, each switched on by
// the face of whoever it belongs to, the week filling in their colours. Bring everyone in: a card for each grown-up,
// all one size (this Mac's own person's for their own phone, each other's an invite by name), then the night gives
// way to the household's hour and Today is there. Joining opens on two cards, the link someone was sent and this
// Mac's code; then "Which one are you?". Setup stays in the window, closed
// and opened again too, until its last step (`store.setupUnderway`).

struct MacSetupView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @Bindable var model: MacSetupModel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    @MainActor
    init(store: HomeStore, router: MacRouter, model: MacSetupModel? = nil) {
        self.store = store
        _router = Bindable(wrappedValue: router)
        _model = Bindable(wrappedValue: model ?? .shared)
    }

    var body: some View {
        Group {
            if store.phase.isRecovering {
                MacRecoverView(store: store, model: model, back: nil)
            } else {
                switch model.stage {
                case .start:
                    MacSetupStart(household: $model.draft.household, choose: choose)
                        .transition(.opacity)
                case .meet:
                    MacMeetFamilyView(store: store, model: model)
                        .transition(.opacity)
                case .week:
                    MacSetupWeekView(store: store, router: router, model: model, joining: false)
                        .transition(.opacity)
                case .join:
                    MacJoinView(store: store, router: router, model: model, back: { model.stage = .start })
                        .transition(.opacity)
                case .recover:
                    MacRecoverView(store: store, model: model, back: { model.stage = .start })
                        .transition(.opacity)
                }
            }
        }
        // One quick fade between setup's screens: nothing slides the whole window, so the next screen is there as
        // its button is clicked.
        .animation(.easeOut(duration: MacSetupView.turn), value: model.stage)
        .onAppear {
            // Closed after the household came to be: back to the step setup was on; asked who, that question.
            if model.persists, store.phase == .member, model.stage == .start || model.stage == .meet {
                model.restore(store.setupStep, personNeeded: store.status?.personNeeded == true)
            }
            takePendingInvite()
        }
        .onChange(of: router.pendingInviteURL) { _, _ in takePendingInvite() }
    }

    /// How long one of setup's screens takes to give way to the next, and setup to Today.
    static let turn: Double = 0.2

    private func choose(_ way: MacSetupStart.Way) {
        switch way {
        case .start: model.stage = .meet
        case .invite: model.stage = .join
        case .recover: model.stage = .recover
        }
    }

    /// A link opened with the app (from Messages, Mail or a browser): straight to joining, which joins by itself.
    private func takePendingInvite() {
        guard let pending = router.pendingInviteURL, let link = InviteLink(pending) else { return }
        router.pendingInviteURL = nil
        guard store.phase == .notSetUp else { return }
        model.open(invite: link)
    }
}

// MARK: The first screen

/// Welcome: the house, lit, takes the larger part of the window. Beside it, one block: "Homefellow" and its line,
/// the household's name (it can wait for the next page, where it's the title), the sun button Start a household,
/// the two other ways in, and what nothing else asks for: no account and no password.
struct MacSetupStart: View {
    enum Way { case start, invite, recover }
    @Binding var household: String
    let choose: (Way) -> Void

    /// The block's width: the field, the sun and the rows on one edge.
    static let block: CGFloat = 300

    /// The painting's share of the window: a little over half at every width, so the house is the first thing seen
    /// and the block beside it keeps its room (at the window's least, exactly its own width and margins).
    static func paintingWidth(window: CGFloat) -> CGFloat {
        max(360, min(900, (window * 0.56).rounded()))
    }

    var body: some View {
        GeometryReader { geo in
            HStack(spacing: 0) {
                MacSetupPainting(width: Self.paintingWidth(window: geo.size.width))
                VStack(alignment: .leading, spacing: 0) {
                    Text("Homefellow")
                        .font(.custom("Gloock-Regular", size: 44))
                        .foregroundStyle(MacPalette.ink)
                        .accessibilityAddTraits(.isHeader)
                    Text("Your family's week, to-dos and home, in one place.")
                        .font(.custom("Onest-Medium", size: 15))
                        .lineSpacing(3)
                        .foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, MacSpace.xs)
                    Text("What do you call your household?")
                        .macText(.heading)
                        .foregroundStyle(MacPalette.ink)
                        .padding(.top, MacSpace.xl)
                    MacField("Household name", text: $household, prompt: "The Riveras", style: .lead)
                        .autocorrectionDisabled()
                        .onSubmit { choose(.start) }
                        .padding(.top, MacSpace.xs)
                    Button("Start a household") { choose(.start) }
                        .buttonStyle(.macPrimary)
                        .controlSize(.large)
                        .keyboardShortcut(.defaultAction)
                        .padding(.top, MacSpace.s)
                    // The other two ways in, on a card as every setup page's choices are.
                    MacRowsCard {
                        MacOptionRow("I have an invite", symbol: "envelope.open") { choose(.invite) }
                        MacOptionRow("Use a recovery code", symbol: "key") { choose(.recover) }
                    }
                    .padding(.top, MacSpace.l)
                    Text("No account, no password. It lives on your family's devices.")
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, MacSpace.m)
                }
                .frame(width: Self.block, alignment: .leading)
                .padding(.horizontal, MacSpace.xxl)
                // In the middle of the page beside the painting, at every width: never against the painting with
                // the rest of the window bare.
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(MacPalette.sheet)
            }
        }
    }
}


// MARK: The painting column

/// The night painting in the window's left column, the house in the middle of it. Nothing is written on its sky:
/// a screen's name is the page's own. `hour` fades the household's hour in over the night (Today's calendars
/// sheet); `dark` paints the windows out (a Mac that was removed); `lights` is how many of its windows are lit while
/// the family is being added (nil: as it was painted, every one).
struct MacSetupPainting: View {
    var hour: String?
    var hourShown = false
    var dark = false
    var lights: Int?
    var width: CGFloat = 360

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// One of the house's lights: its pane, and the pool of light it throws (its middle and how far it reaches),
    /// as fractions of the painting's width and height.
    struct Light {
        let pane: CGRect
        let centre: CGPoint
        let reach: CGSize
    }

    /// The lights in the order they come on: the porch lantern (always lit), the door's window, the front window,
    /// the attic.
    static let lights: [Light] = [
        Light(pane: lit[3], centre: CGPoint(x: 0.611, y: 0.625), reach: CGSize(width: 0.052, height: 0.12)),
        Light(pane: lit[2], centre: CGPoint(x: 0.644, y: 0.655), reach: CGSize(width: 0.034, height: 0.10)),
        Light(pane: lit[1], centre: CGPoint(x: 0.7695, y: 0.645), reach: CGSize(width: 0.118, height: 0.15)),
        Light(pane: lit[0], centre: CGPoint(x: 0.76, y: 0.4415), reach: CGSize(width: 0.062, height: 0.085)),
    ]

    /// The lit parts of the night painting, as fractions of its width and height (RemovedScreen.swift).
    static let lit: [CGRect] = [
        CGRect(x: 0.721, y: 0.392, width: 0.078, height: 0.099),
        CGRect(x: 0.697, y: 0.567, width: 0.145, height: 0.144),
        CGRect(x: 0.633, y: 0.615, width: 0.022, height: 0.052),
        CGRect(x: 0.601, y: 0.594, width: 0.017, height: 0.056),
    ]

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                painting("plate-night", in: geo.size, dark: dark)
                if let hour {
                    painting(hour, in: geo.size, dark: false).opacity(hourShown ? 1 : 0)
                }
                if dark { MacPalette.night.opacity(0.45) }
            }
        }
        .background(MacPalette.night)
        .frame(width: width)
        .clipped()
    }

    /// Where the painting goes in a column of `size`: the whole house (53% to 96% across the picture) inside the
    /// column with a margin, its ground running to the column's foot, the sky above it fading into the night.
    static func frame(image: CGSize, in size: CGSize) -> CGRect {
        let aspect = image.width / max(1, image.height)
        let houseLeft: CGFloat = 0.53, houseWidth: CGFloat = 0.43
        let fitsHouse = (size.width - MacSpace.l * 2) / houseWidth
        let w = min(size.height * aspect, fitsHouse)
        let h = w / aspect
        let x = (size.width - houseWidth * w) / 2 - houseLeft * w
        return CGRect(x: x, y: size.height - h, width: w, height: h)
    }

    /// A painting in the column, the house whole and its ground at the foot.
    @ViewBuilder
    private func painting(_ name: String, in size: CGSize, dark: Bool) -> some View {
        if let img = MacAssets.bundledImage(named: name), img.size.height > 0 {
            let f = Self.frame(image: img.size, in: size)
            let w = f.width
            ZStack(alignment: .topLeading) {
                Image(nsImage: img).resizable().frame(width: w, height: f.height)
                    // Its sky fades into the night above it, so there's no edge where the picture starts.
                    .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.18)],
                                         startPoint: .top, endPoint: .bottom))
                if let lights, !dark { houseLights(img, size: f.size, lit: lights) }
                if dark {
                    ForEach(Self.lit.indices, id: \.self) { i in
                        let r = Self.lit[i]
                        RoundedRectangle(cornerRadius: 2)
                            .fill(Color(red: 0.11, green: 0.12, blue: 0.25))
                            .frame(width: r.width * w, height: r.height * f.height)
                            .offset(x: r.minX * w, y: r.minY * f.height)
                            .blur(radius: 1.5)
                    }
                }
            }
            .offset(x: f.minX, y: f.minY)
            .accessibilityHidden(true)
        }
    }
}

extension MacSetupPainting {
    /// The house while the family is being added: dimmed where it stands, each window that isn't lit yet a dark
    /// pane, and round each light that's on the painting as it was painted, in the pool of light it throws. The
    /// porch lantern is always on. Drawn in the painting's own measures.
    @ViewBuilder
    fileprivate func houseLights(_ img: NSImage, size: CGSize, lit: Int) -> some View {
        let picture = Image(nsImage: img).resizable().frame(width: size.width, height: size.height)
        ZStack(alignment: .topLeading) {
            picture
                .saturation(0.6)
                .colorMultiply(Color(white: 0.5))
                .mask(alignment: .topLeading) {
                    Self.pool(centre: CGPoint(x: 0.745, y: 0.58), reach: CGSize(width: 0.27, height: 0.44), solid: 0.38, in: size)
                }
                .opacity(1 - Double(min(lit, HouseLights.windows)) / Double(HouseLights.windows) * 0.94)
            ForEach(Self.lights.indices, id: \.self) { i in
                let light = Self.lights[i]
                let on = i == 0 || lit >= i
                RoundedRectangle(cornerRadius: 2)
                    .fill(LinearGradient(colors: [Color(red: 0.078, green: 0.09, blue: 0.224), Color(red: 0.039, green: 0.051, blue: 0.145)],
                                         startPoint: .topLeading, endPoint: .bottomTrailing))
                    .frame(width: light.pane.width * size.width, height: light.pane.height * size.height)
                    .offset(x: light.pane.minX * size.width, y: light.pane.minY * size.height)
                    .blur(radius: 0.5)
                    .opacity(on ? 0 : 1)
                picture
                    .mask(alignment: .topLeading) { Self.pool(centre: light.centre, reach: light.reach, solid: 0.42, in: size) }
                    .opacity(on ? 1 : 0)
            }
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .animation(reduceMotion ? .easeInOut(duration: 0.2) : .easeOut(duration: 0.9), value: lit)
        .allowsHitTesting(false)
    }

    /// A soft-edged oval of the painting: whole to `solid` of the way out, gone at its edge.
    fileprivate static func pool(centre: CGPoint, reach: CGSize, solid: CGFloat, in size: CGSize) -> some View {
        let w = reach.width * size.width * 2, h = reach.height * size.height * 2
        return EllipticalGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: solid),
                                          .init(color: .clear, location: 1)], center: .center)
            .frame(width: w, height: h)
            .offset(x: centre.x * size.width - w / 2, y: centre.y * size.height - h / 2)
    }
}

// MARK: A page's heading

/// A setup page's head: the screen's one Gloock, at the size the family's page says the household's name, and one
/// quiet line under it kept to a reading measure (two sentences each start a line of their own). What stands under
/// it is made of the family's own faces, never a drawing.
struct MacSetupHeadline: View {
    let title: String
    var line: String?

    /// The family's page's own title size (`MacMeetFamilyView`).
    static let size: CGFloat = 30
    /// The line's measure: it breaks into even lines under the heading, never one long one and a word.
    static let measure: CGFloat = 380

    init(_ title: String, line: String? = nil) {
        self.title = title
        self.line = line
    }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            Text(title)
                .font(.custom("Gloock-Regular", size: Self.size))
                .foregroundStyle(MacPalette.ink)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            if let line, !line.isEmpty {
                MacSentenceLines(line)
                    .font(.custom("Onest-Regular", size: 15))
                    .lineSpacing(3)
                    .foregroundStyle(MacPalette.ink2)
                    .frame(maxWidth: Self.measure, alignment: .leading)
            }
        }
    }
}

extension EnvironmentValues {
    /// Whether a panel that names itself (a wait, a code to hold beside) stands as a setup page's head rather than
    /// in a sheet: there it says its name and its line as every setup page does.
    @Entry var macPanelOnSetupPage = false
    /// The least a flow's sun is wide: the guide's wide main button, the same on every step. A strip that also
    /// holds words set apart lets it hug its own words when the row would otherwise break in two.
    @Entry var macPrimaryLeast: CGFloat = 300
}

/// A panel's own name (the wait for a copy, the household coming across side by side): Gloock at the display size in
/// a sheet, at a setup page's own size where it stands as a setup page's head, exactly where every page's name does.
struct MacPanelTitle: View {
    let words: String
    @Environment(\.macPanelOnSetupPage) private var onPage

    /// The display size, in a sheet.
    static let inSheet: CGFloat = 26

    init(_ words: String) { self.words = words }

    var body: some View {
        Text(words)
            .font(.custom("Gloock-Regular", size: onPage ? MacSetupHeadline.size : Self.inSheet))
            .foregroundStyle(MacPalette.ink)
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityAddTraits(.isHeader)
    }
}

/// The line under a panel's own name: a sheet's body words, or on a setup page the page's own quiet line at its
/// reading measure, with the room a page leaves before what follows.
struct MacPanelLine: View {
    let words: String
    @Environment(\.macPanelOnSetupPage) private var onPage

    init(_ words: String) { self.words = words }

    var body: some View {
        if onPage {
            // A panel's parts stand a small step apart; a page's line stands closer under its name, and what
            // follows a full step under the line.
            MacSentenceLines(words)
                .font(.custom("Onest-Regular", size: 15))
                .lineSpacing(3)
                .foregroundStyle(MacPalette.ink2)
                .frame(maxWidth: MacSetupHeadline.measure, alignment: .leading)
                .padding(.top, MacSpace.xs - MacSpace.s)
                .padding(.bottom, MacSpace.l - MacSpace.s)
        } else {
            Text(words).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A strip's row with something that removes for good: the sun (and what stands beside it) leading, the red words
/// at the trailing end of the same row, set apart as a sheet's foot sets them. A long household's name keeps them
/// on the one row by letting the sun hug its own words; only where even that hasn't room do the red words stand
/// under the sun on the leading edge, whole on one line.
struct MacSetupStripRow<Ways: View, Apart: View>: View {
    @ViewBuilder var ways: Ways
    @ViewBuilder var apart: Apart

    /// The least room between the sun's side and the words set apart.
    static var room: CGFloat { MacSpace.m }

    var body: some View {
        ViewThatFits(in: .horizontal) {
            row
            row.environment(\.macPrimaryLeast, 0)
            VStack(alignment: .leading, spacing: MacSpace.s) {
                HStack(spacing: MacSpace.s) { ways }
                apart
            }
        }
    }

    private var row: some View {
        HStack(spacing: 0) {
            HStack(spacing: MacSpace.s) { ways }
            Spacer(minLength: Self.room)
            apart
        }
    }
}

// MARK: The page beside it

/// A setup page's measures, the same on every screen.
enum MacSetupLayout {
    /// The one measure every page's head, cards and strip keep.
    static let measure: CGFloat = 560

    /// The room over a page's head, the same on every page: none in the window at its least height, more as the
    /// window grows (three tenths of what it gains), so a short page stands a little above the middle and a long one
    /// still starts in the same spot.
    static func headDrop(height: CGFloat) -> CGFloat {
        max(0, min(120, ((height - MacWindowBounds.least.height) * 0.3).rounded()))
    }

    /// The painting's column: a third of the window, so the house grows with the window and the page keeps the
    /// larger part; never so narrow that the house is a thumbnail, never so wide that the page is the smaller part.
    static func painting(window: CGFloat) -> CGFloat {
        max(300, min(520, (window * 0.34).rounded()))
    }
}

/// Setup's window: the night painting in its column at the leading edge (a third of the window) and the page beside
/// it, whose one column stands in the middle of the room it's given.
struct MacSetupWindow<Page: View>: View {
    /// The house's windows painted out (a Mac that was removed).
    var dark = false
    /// How many of the house's windows are lit while the family is being added (nil: every one).
    var lights: Int?
    @ViewBuilder var page: Page

    var body: some View {
        GeometryReader { geo in
            HStack(spacing: 0) {
                MacSetupPainting(dark: dark, lights: lights, width: MacSetupLayout.painting(window: geo.size.width))
                page
            }
        }
    }
}

/// The cream page, one architecture for every setup screen: an optional Back at its top (⌘[); its head (the
/// screen's one Gloock and one quiet line) in one spot whatever the page holds; what it holds, on one measure; and
/// the strip at its foot over a hairline. A page that draws a head of its own (the family's, typed in place) stands
/// it in that same spot. The measure stands in the middle of the page's width, so a wide window has the same room
/// on both sides of it; Back, the head, what the page holds and the strip's buttons share its leading edge, and the
/// strip's rule runs the page's whole width.
struct MacSetupPage<Content: View, Strip: View>: View {
    var back: (() -> Void)?
    /// The page's name, in Gloock.
    var title: String?
    /// One quiet line under it.
    var line: String?
    /// Whether what's added keeps the page's foot in view (a page that grows downwards as it's answered). A page
    /// read from its top, with a list under it (the calendars), stays at its top instead.
    var keepsFoot = true
    @ViewBuilder var content: Content
    @ViewBuilder var strip: Strip
    @State private var height: CGFloat = MacWindowBounds.opens.height

    @Environment(\.macSetupGround) private var ground

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                if let back {
                    Button(action: back) {
                        Label("Back", systemImage: "chevron.left")
                            .macText(.item)
                            .foregroundStyle(MacPalette.ink)
                    }
                    .buttonStyle(.macTextLink)
                    .keyboardShortcut("[", modifiers: .command)
                    .help("Back (⌘[)")
                }
                Spacer()
            }
            .frame(height: MacSpace.xl)
            .frame(maxWidth: MacSetupLayout.measure, alignment: .leading)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, MacSpace.xl)
            .padding(.top, MacSpace.m)
            MacSheetScroll {
                VStack(alignment: .leading, spacing: MacSpace.l) {
                    if let title { MacSetupHeadline(title, line: line) }
                    content
                }
                .frame(maxWidth: MacSetupLayout.measure, alignment: .leading)
                .frame(maxWidth: .infinity)
                .padding(.horizontal, MacSpace.xl)
                .padding(.top, MacSpace.m + MacSetupLayout.headDrop(height: height))
                .padding(.bottom, MacSpace.m)
                .environment(\.macPanelOnSetupPage, true)
            }
            .defaultScrollAnchor(keepsFoot ? .bottom : .top, for: .sizeChanges)
            // The strip with its rule only when there's something in it: a page with nothing to ask has no empty
            // footer under a stray line.
            if Strip.self != EmptyView.self {
                VStack(alignment: .leading, spacing: MacSpace.s) {
                    strip
                }
                .controlSize(.large)
                .frame(maxWidth: MacSetupLayout.measure, alignment: .leading)
                .frame(maxWidth: .infinity)
                .padding(.horizontal, MacSpace.xl)
                .padding(.vertical, MacSpace.m)
                .overlay(alignment: .top) { MacHairline() }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(ground)
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
    }
}

extension EnvironmentValues {
    /// What a setup page stands on: the sheet's cream in setup's own window, the paper in a modal (the calendars
    /// sheet, as every modal).
    @Entry var macSetupGround: Color = MacPalette.sheet
}

/// One of a question's answers: a capsule, ink when it's the one already said.
struct MacTapChoice: View {
    let title: String
    var chosen = false
    let action: () -> Void

    var body: some View {
        Button(title, action: action)
            .buttonStyle(.macCapsule(chosen: chosen))
    }
}

/// A line saying why something didn't work: error red only for what failed and needs the person; a wait (no
/// connection) is said in ink 2.
struct MacSetupLine: View {
    let text: String
    var failed = true

    var body: some View {
        Text(text)
            .macText(.body)
            .foregroundStyle(failed ? MacPalette.error : MacPalette.ink2)
            .fixedSize(horizontal: false, vertical: true)
    }

    /// Whether a sentence is a wait for a connection (said in ink 2), not a failure.
    static func isWait(_ text: String) -> Bool {
        text.contains("needs a connection") || text.hasPrefix("Not connected")
    }
}

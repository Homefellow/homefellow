import AppKit
import SwiftUI

// Bring everyone in (ADR 006 section 5, "Lights on"; docs/app.md section 5): setup's last page, with one job, made
// as every setup page is: its heading, one sentence, then the family's own faces. Here they are the household's
// grown-ups, each on a card of one size, side by side across the page's measure in the order they were added: this
// Mac's own person first, in already on this Mac and offered their own phone; then each other grown-up, by name.
// (Someone on their own has the one card, lying across the same measure.)
// Every card has the same two ways in, Send a link and Scan a QR code, both quiet: the page's one sun is Enter your
// home, and nobody has to be invited now. Children's devices are Settings', not setup's.

struct MacSetupInvitePage: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Enter your home: setup ends.
    let finished: () -> Void

    /// Whose device has joined since the page opened: the person, and the device's name ("Jo's iPhone").
    @State private var joined: [RowID: String] = [:]
    /// The devices here when the page opened; one that's new and has said whose it is has joined.
    @State private var devicesAtOpen: Set<String>?
    @State private var order = FamilyOrder.recorded

    /// The household's grown-ups in the order they stood on the family's page, this Mac's person first.
    private var grownUps: [EntitySummary] {
        FamilyOrder.sorted(store.lists.people.filter { $0.livesHere != false }, recorded: order, me: store.me)
            .filter { $0.kind == "adult" || $0.id == store.me }
    }
    private var me: EntitySummary? { grownUps.first { $0.id == store.me } }
    /// Who there is to invite.
    private var others: [EntitySummary] { grownUps.filter { $0.id != store.me } }

    var body: some View {
        MacSetupPage(back: nil, title: InvitePageWords.heading, line: InvitePageWords.line) {
            MacInviteLineUp(store: store, router: router, me: me, others: others, joined: joined)
        } strip: {
            // The page's one sun. Nobody has to be invited first.
            Button("Enter your home", action: finished)
                .buttonStyle(.macPrimary)
                .keyboardShortcut(.defaultAction)
        }
        .task(id: store.revision) { await lookForJoins() }
    }

    /// A device that's new since the page opened and has said whose it is: that person is in (this Mac's own
    /// person too, once their phone is).
    private func lookForJoins() async {
        guard let devices = try? await store.read({ try await $0.devices() }) else { return }
        let named = devices.filter { !$0.thisDevice && $0.removedAt == nil && $0.person != nil }
        guard let before = devicesAtOpen else {
            devicesAtOpen = Set(named.map(\.device))
            return
        }
        for new in named where !before.contains(new.device) {
            guard let person = new.person, joined[person] == nil else { continue }
            withAnimation(.easeOut(duration: 0.3)) { joined[person] = new.name ?? "A new phone" }
            JoinedNotices.markAnnounced(new.device)
            store.joinedNotice = nil
        }
    }
}

/// The grown-ups' cards, all one size: two side by side across the page's measure (this Mac's person and the other
/// grown-up), a grid two across for more; one to a row where the page is too narrow for two. The cards of a row are
/// one height. Someone on their own has one card lying across the whole measure (their face beside its words), so
/// the page is as wide with one grown-up as with two.
struct MacInviteLineUp: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// This Mac's own person.
    let me: EntitySummary?
    /// The other grown-ups, in the order they were added.
    let others: [EntitySummary]
    /// Whose device has joined: the person, and the device's name.
    let joined: [RowID: String]

    @State private var width: CGFloat = 560

    /// A face on a card: larger than the family's page drew it, the page's one picture.
    static let face: CGFloat = 96
    static let gap: CGFloat = MacSpace.s
    /// The least a card is wide: its two ways in whole, each on one line.
    static let least: CGFloat = 216

    /// How many cards stand side by side: two wherever there's room for two and more than one card.
    static func across(cards: Int, width: CGFloat) -> Int {
        cards > 1 && width >= 2 * least + gap ? 2 : 1
    }

    /// A card's width: half the page's measure beside another; the page's own width where only one fits, and for
    /// the one card of someone on their own.
    static func card(cards: Int, width: CGFloat) -> CGFloat {
        let half = ((width - gap) / 2).rounded(.down)
        return cards > 1 && half >= least ? half : width
    }

    /// Whether the one card lies across the page (its face beside its words and its two ways in side by side):
    /// wherever two cards would have stood side by side.
    static func lies(cards: Int, width: CGFloat) -> Bool {
        cards == 1 && width >= 2 * least + gap
    }

    /// Whose card each is: this Mac's person's own first, then the others'; with nobody known at all, one for a
    /// phone.
    private var places: [MacInviteCard.Whose] {
        let mine: [MacInviteCard.Whose] = me.map { [.mine($0)] } ?? []
        let theirs = others.map { MacInviteCard.Whose.other($0) }
        return mine.isEmpty && theirs.isEmpty ? [.mine(nil)] : mine + theirs
    }

    var body: some View {
        let places = places
        let across = Self.across(cards: places.count, width: width)
        let rows = stride(from: 0, to: places.count, by: across).map { Array(places[$0..<min($0 + across, places.count)]) }
        VStack(alignment: .leading, spacing: Self.gap) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                // The cards of a row share its width equally (`card(cards:width:)`), whatever the page gives it: they
                // take the room they're offered and ask for none, so the row is never wider than the page's column.
                HStack(alignment: .top, spacing: Self.gap) {
                    ForEach(row) { whose in
                        MacInviteCard(store: store, router: router, whose: whose, joined: whose.person.flatMap { joined[$0.id] },
                                      lies: Self.lies(cards: places.count, width: width))
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                    // A third card alone on its row keeps its half: the other half stays empty.
                    if row.count < across {
                        Color.clear.frame(maxWidth: .infinity).frame(height: 0).accessibilityHidden(true)
                    }
                }
                // One height for the cards of a row: the taller one's.
                .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

/// One grown-up's card: their face in their ring at the family's page's size and more, what the card is for ("Add
/// your phone" on this Mac's own person's, "Invite Jo" on another's) with one line under it, and at its foot the two
/// ways in, one over the other and alike: Send a link and Scan a QR code. At its corner, quietly, where they stand:
/// "This Mac" on this Mac's person's, "Joined" once another's device is in. Each card makes its own invite the first
/// time it's needed; each works once, for a day. Once the device joins, the card says so (their face ticked, in a ring
/// of light as it happens) and its ways in go.
struct MacInviteCard: View {
    /// Whose card it is.
    enum Whose: Identifiable {
        /// This Mac's own person: in already on this Mac, and offered their phone. (Nil when nobody's known: a
        /// phone's card with no face.)
        case mine(EntitySummary?)
        case other(EntitySummary)

        var person: EntitySummary? {
            switch self {
            case .mine(let p): p
            case .other(let p): p
            }
        }

        var isMine: Bool { if case .mine = self { true } else { false } }
        var id: String { person?.id ?? "phone" }
    }

    let store: HomeStore
    @Bindable var router: MacRouter
    let whose: Whose
    /// Their device's name once it has joined ("Jo's iPhone").
    let joined: String?
    /// The one card of someone on their own, across the page's measure: the face at its leading edge, the words
    /// beside it from their own edge, the two ways in side by side under them.
    var lies = false

    @State private var link: InviteLink?
    @State private var failure: String?
    @State private var asking = false
    @State private var showingCode = false
    /// How the link went: copied (to paste where it's going), or sent some other way.
    @State private var went: InvitePageWords.Went?
    @State private var sharer = MacSharer()

    static let inset = EdgeInsets(top: 20, leading: MacSpace.m, bottom: MacSpace.m, trailing: MacSpace.m)
    /// The room round a card that lies across the page, and between its face and its words.
    static let insetAcross: CGFloat = 20

    /// The name the card's words go by: another grown-up's; nil on this Mac's person's own (it says "your").
    private var name: String? { whose.isMine ? nil : whose.person?.name }

    var body: some View {
        Group {
            if lies {
                HStack(alignment: .center, spacing: Self.insetAcross) {
                    picture
                    VStack(alignment: .leading, spacing: 0) {
                        words(.leading)
                        if joined == nil {
                            HStack(spacing: MacSpace.xs) { ways }
                                .padding(.top, MacSpace.m)
                                .transition(.opacity)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(Self.insetAcross)
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                VStack(spacing: 0) {
                    picture
                    words(.center).padding(.top, MacSpace.s)
                    if joined == nil {
                        // The two ways in stand on the card's foot, so a row's cards line theirs up whatever is said above.
                        Spacer(minLength: MacSpace.m)
                        VStack(spacing: MacSpace.xs) { ways }
                            .transition(.opacity)
                    }
                }
                .padding(Self.inset)
                // In, what's left stands in the card's middle; with something to do, from its top.
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: joined == nil ? .top : .center)
            }
        }
        .macCard()
        .overlay(alignment: .topTrailing) { status.padding(MacSpace.xs + 2) }
        .animation(.easeOut(duration: 0.3), value: joined)
        .accessibilityElement(children: .contain)
        .sheet(isPresented: $showingCode) {
            if let link {
                MacInviteCodeSheet(title: name.map { InviteCodeWords.title(name: $0) } ?? InviteCodeWords.yoursTitle, url: link.url,
                                   line: name.map { InviteCodeWords.line(name: $0, household: store.household?.name) }
                                       ?? InviteCodeWords.yoursLine(household: store.household?.name)) { showingCode = false }
            }
        }
    }

    /// What the card is for, and one line under it: in the card's middle under the face, or from their own leading
    /// edge beside it.
    private func words(_ alignment: HorizontalAlignment) -> some View {
        let waits = failure.map(MacSetupLine.isWait) ?? true
        return VStack(alignment: alignment, spacing: 2) {
            Text(InvitePageWords.title(name: name, joined: joined != nil))
                .font(.custom("Onest-SemiBold", size: 17))
                .foregroundStyle(MacPalette.ink)
                .lineLimit(1)
                .minimumScaleFactor(0.85)
                .accessibilityAddTraits(.isHeader)
            Text(Self.keptTogether(failure ?? InvitePageWords.row(name: name, joined: joined, went: went)))
                .macText(.body)
                .foregroundStyle(waits ? MacPalette.ink2 : MacPalette.error)
                .multilineTextAlignment(alignment == .center ? .center : .leading)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    /// The two ways in, alike: one over the other on a card that stands, side by side on one that lies.
    @ViewBuilder
    private var ways: some View {
        Button { Task { await send() } } label: { MacHeaderLabel("Send a link", symbol: "paperplane") }
            .buttonStyle(.macPush(wide: true))
            .disabled(asking)
            .background(MacSharerAnchor(sharer: sharer))
        Button { Task { if await ready() { showingCode = true } } } label: { MacHeaderLabel("Scan a QR code", symbol: "qrcode") }
            .buttonStyle(.macPush(wide: true))
            .disabled(asking)
    }

    /// A line's last three words stay on one line: "The invite works once," then "for a day.", never "a day."
    /// alone under the rest.
    static func keptTogether(_ line: String) -> String {
        var out = line
        for _ in 0..<2 {
            guard let space = out.lastIndex(of: " ") else { break }
            out.replaceSubrange(space...space, with: "\u{00A0}")
        }
        return out
    }

    /// Where they stand, at the card's corner: "This Mac" on this Mac's own person's card, "Joined" on another's
    /// once their device is in. Nothing while there's nothing to say.
    @ViewBuilder
    private var status: some View {
        if let words = InvitePageWords.status(mine: whose.isMine && whose.person != nil, joined: joined != nil) {
            HStack(spacing: 4) {
                Image(systemName: "checkmark").font(.system(size: 9, weight: .bold))
                Text(words).font(.custom("Onest-SemiBold", size: 11))
            }
            .foregroundStyle(MacPalette.ink2)
            .padding(.horizontal, MacSpace.xs)
            .frame(height: 22)
            .background(MacPalette.ink.opacity(0.06), in: Capsule(style: .continuous))
            .accessibilityElement(children: .combine)
        }
    }

    /// Their face in their ring; ticked once their device is in. With nobody known, a phone.
    @ViewBuilder
    private var picture: some View {
        Group {
            if let person = whose.person {
                MacAvatarView(store: store, id: person.id, name: person.name, picture: person.picture,
                              ring: MacPalette.person(person.colour), size: MacInviteLineUp.face)
            } else {
                MacPhoneFace(colour: MacPalette.ink2, size: MacInviteLineUp.face)
            }
        }
        .modifier(MacRingOfLight(trigger: joined == nil ? 0 : 1))
        .overlay(alignment: .bottomTrailing) { if joined != nil { MacChosenBadge(side: 22).offset(x: 1, y: 1) } }
    }

    /// Send a link: the invite, made the first time it's needed, in the Mac's share menu with its message.
    private func send() async {
        guard await ready(), let link else { return }
        sharer.share([SetupWords.shareMessage(store.household?.name), link.url]) { service in
            went = service.localizedCaseInsensitiveContains("copy") ? .copied : .sent
        }
    }

    /// Makes the invite the first time it's needed (a grown-up's, for this Mac's own person's phone too: whose it
    /// is, is said on the phone as it joins); says so in one line when there's no connection.
    private func ready() async -> Bool {
        if link != nil { return true }
        asking = true
        defer { asking = false }
        do {
            let text = try await store.read { try await $0.invite(adult: true) }
            link = InviteLink(invite: text)
            failure = nil
            return true
        } catch {
            failure = InviteRules.inviteFailure(error)
            return false
        }
    }
}

/// A phone that's nobody's face (a card with nobody known): drawn as a letter's face is, a wash and a quiet edge of
/// its colour with the phone in it.
struct MacPhoneFace: View {
    let colour: Color
    var size: CGFloat = 96
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        ZStack {
            Circle().fill(MacPalette.row)
            Circle().fill(colour.opacity(MacAvatarLook.wash(dark: scheme == .dark)))
            Circle().strokeBorder(colour.opacity(MacAvatarLook.edge), lineWidth: MacAvatarLook.edgeWidth(size))
            Image(systemName: "iphone").font(.system(size: size * 0.4, weight: .regular)).foregroundStyle(colour)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

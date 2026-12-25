import CoreImage.CIFilterBuiltins
import SwiftUI

// docs/app.md section 5, "Inviting the other parent", and Settings' Invite someone (section 20): "Invite Jo" when
// there's exactly one other grown-up, otherwise "Invite someone"; "Send Jo a link. It works once, for a day."; Send a
// link (the share sheet, with "Join the Riveras on Homefellow" and the link); Show a code to scan (the code large,
// with Done); Later. Inviting needs a connection, and says so at its button.

/// The invite sheet opened from Today's offer.
struct InviteSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var wanted: CGFloat?

    var body: some View {
        InviteContent(adult: true, heightWanted: { wanted = $0 }) { dismiss() }
            .presentationDetents(InviteContent.detents(wanted: wanted, largeText: typeSize.isAccessibilitySize))
            .presentationDragIndicator(.visible)
    }
}

struct InviteContent: View {
    /// A grown-up's phone, or a child's device.
    let adult: Bool
    /// The height it needs, so a sheet holding it fits it rather than leaving a blank under the words.
    var heightWanted: (CGFloat) -> Void = { _ in }
    /// The link went, Done on the code, or Later.
    let finished: () -> Void

    /// A sheet's height for it: what it needs (the grabber above), or the whole screen at the largest sizes.
    static func detents(wanted: CGFloat?, largeText: Bool) -> Set<PresentationDetent> {
        if largeText { return [.large] }
        return [wanted.map { .height($0 + 24) } ?? .medium]
    }

    @Environment(HomeStore.self) private var store
    @State private var link: InviteLink?
    @State private var failure: String?
    @State private var asking = false
    @State private var sharing = false
    @State private var showingCode = false
    @State private var nearby = false
    @State private var copied = false
    /// The phones here when the invite opened; one that's new and has said whose it is has joined.
    @State private var phonesAtOpen: Set<String>?
    /// "Sam's iPhone joined.", said in place of the invite once the join arrives.
    @State private var joined: String?

    private var me: RowID? { store.me }
    private var otherGrownUps: [String] { store.lists.people.filter { $0.kind == "adult" && $0.id != me }.map(\.name) }
    private var words: (heading: String, line: String) { SetupWords.invite(otherGrownUps: otherGrownUps, child: !adult) }

    var body: some View {
        FitsOrScrolls {
        if let joined {
            SheetWords(heading: joined) {
                EmptyView()
            } main: {
                Button("Done", action: finished).buttonStyle(.main)
            } quiet: {
                EmptyView()
            }
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { heightWanted($0) }
        } else {
            SheetWords(heading: words.heading) {
                Text(words.line).hfText(.body).foregroundStyle(Palette.ink2)
                if adult { Text(SetupWords.grownUpCan).hfText(.body).foregroundStyle(Palette.ink2) }
                if let failure { Text(failure).hfText(.body).foregroundStyle(Palette.ink2) }
                if copied { Text("Copied").hfText(.body).foregroundStyle(Palette.ink2) }
            } main: {
                Button("Send a link") { Task { if await ready() { sharing = true } } }
                    .buttonStyle(.main)
                    .disabled(asking)
            } quiet: {
                // Side by side: scan the new phone's code and bring them in at once.
                if !AppleChannel.current.isolated {
                    Button("They're here with me") { nearby = true }
                        .borderedCapsule().frame(maxWidth: .infinity)
                }
                Button("Show a code to scan") { Task { if await ready() { showingCode = true } } }
                    .borderedCapsule().frame(maxWidth: .infinity)
                    .disabled(asking)
                Button("Later", action: finished).borderedCapsule().frame(maxWidth: .infinity)
            }
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { heightWanted($0) }
        }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        // While open: each round that brings something is looked at for the phone joining.
        .task(id: store.revision) { await lookForTheJoin() }
        .sheetBackground()
        .onAppear {
            #if DEBUG
            DebugInvite.clear()
            #endif
        }
        .sheet(isPresented: $sharing) {
            if let link {
                ShareSheet(items: [InviteShareItem(url: link.url, title: SetupWords.shareMessage(store.household?.name))], finishedWith: { sent, type in
                    sharing = false
                    // Copied: said, and the invite stays, so the link can be pasted where it's going.
                    if sent, type == .copyToPasteboard {
                        copied = true
                    } else if sent {
                        finished()
                    }
                })
                .presentationDetents([.medium, .large])
            }
        }
        .sheet(isPresented: $nearby) {
            NearSendSheet(purpose: .someoneHere, adult: adult, childrenOnly: !adult, sendALink: { nearby = false; Task { if await ready() { sharing = true } } }) {
                nearby = false
            }
        }
        .sheet(isPresented: $showingCode) {
            if let link {
                // Done goes back to the invite, not past it: Send a link and Later are still there.
                InviteCodeSheet(url: link.url, line: SetupWords.scanLine(otherGrownUps: otherGrownUps, child: !adult)) {
                    showingCode = false
                }
            }
        }
    }

    private func lookForTheJoin() async {
        guard joined == nil, let devices = try? await store.read({ try await $0.devices() }) else { return }
        let named = devices.filter { !$0.thisDevice && $0.removedAt == nil && $0.person != nil }
        guard let before = phonesAtOpen else {
            phonesAtOpen = Set(named.map(\.device))
            return
        }
        if let new = named.first(where: { !before.contains($0.device) }) {
            withAnimation(Motion.or(Motion.rowFades, reduce: false)) { joined = "\(new.name ?? "A new phone") joined." }
            Haptics.success()
            JoinedNotices.markAnnounced(new.device)
            // Said here, so not again as the note at the foot.
            store.joinedNotice = nil
        }
    }

    /// Makes the invite the first time it's needed; says so in one line when there's no connection.
    private func ready() async -> Bool {
        if link != nil { return true }
        asking = true
        defer { asking = false }
        do {
            let text = try await store.read { [adult] in try await $0.invite(adult: adult) }
            link = InviteLink(invite: text)
            #if DEBUG
            DebugInvite.keep(link?.url.absoluteString ?? "")
            #endif
            failure = nil
            return true
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .inviting) ?? "Inviting needs a connection."
            return false
        } catch {
            failure = "Inviting needs a connection."
            return false
        }
    }
}

/// "Show a code to scan": the code large in the middle, the line under it, and Done.
struct InviteCodeSheet: View {
    let url: URL
    let line: String
    let done: () -> Void

    var body: some View {
        NavigationStack {
            VStack(spacing: Space.l) {
                Spacer(minLength: 0)
                if let image = Self.code(url.absoluteString) {
                    Image(uiImage: image)
                        .interpolation(.none)
                        .resizable()
                        .scaledToFit()
                        .padding(Space.m)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: 16))
                        .frame(maxWidth: 300)
                        .accessibilityLabel("The invite's code")
                }
                Text(line).hfText(.body).foregroundStyle(Palette.ink2).multilineTextAlignment(.center)
                Spacer(minLength: 0)
            }
            .sideMargins()
            .frame(maxWidth: .infinity)
            .sheetBackground()
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done", action: done) } }
        }
        .presentationDragIndicator(.visible)
    }

    /// The link drawn as a QR code, sharp at any size.
    static func code(_ text: String) -> UIImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let out = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 10, y: 10)),
              let cg = CIContext().createCGImage(out, from: out.extent) else { return nil }
        return UIImage(cgImage: cg)
    }
}

#if DEBUG
/// For the harness, which can't reach the share sheet: the last link made, beside the household. Gone once the
/// invite has been used (a phone joined after it was made) or has run out (a day).
enum DebugInvite {
    static var file: URL? {
        (try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true))?
            .appendingPathComponent("last-invite.txt")
    }

    static func keep(_ link: String) {
        if let file { try? Data(link.utf8).write(to: file) }
    }

    /// Removes the link if it's more than a day old, or `joined` (the newest phone's joining) came after it.
    static func clear(ifUsedBy newestJoin: Date? = nil) {
        guard let file, let made = (try? FileManager.default.attributesOfItem(atPath: file.path))?[.modificationDate] as? Date else { return }
        if Date.now.timeIntervalSince(made) > 86_400 || (newestJoin.map { $0 > made } ?? false) {
            try? FileManager.default.removeItem(at: file)
        }
    }
}
#endif

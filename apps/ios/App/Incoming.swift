import SwiftUI

// What's handed to Homefellow from outside (docs/app.md, "Share handoff"): a CSV opened from Files goes to the
// address book's import; what Share → Homefellow left in the app group's inbox goes there too, or, for photos, to
// Save to Photos. Only on a phone or iPad that belongs and isn't a family screen; elsewhere it's set aside.

@MainActor
enum Incoming {
    /// A link the app was opened with (the scene delegate's): a file (a CSV from Files), homefellow://share-inbox,
    /// which takes the inbox now, or an invite. Any other link is someone else's to handle.
    static func open(_ url: URL, store: HomeStore, router: Router) {
        if url.isFileURL {
            route([url], store: store, router: router)
        } else if IncomingShare.isInboxLink(url) {
            takeInbox(store: store, router: router)
        } else {
            openWeb(url, store: store, router: router)
        }
    }

    /// An invite link (homefellow://… or https://homefellow.org/join…) that opened the app: before there's a household,
    /// and on a removed or restored phone's screen, it goes to joining (`SetupModel.open`, whose invite the join screen
    /// takes); someone already in the household is told so. While the household is still opening
    /// it waits until it's open.
    static func openWeb(_ url: URL, store: HomeStore, router: Router) {
        guard InviteLink(url.absoluteString) != nil else { return }
        // The state on screen: debug builds may show another (`router.lookAs`), and a link goes where it shows.
        #if DEBUG
        let phase = router.lookAs ?? store.phase
        #else
        let phase = store.phase
        #endif
        if phase == .opening {
            waitingLinks.append(url)
        } else if phase == .member {
            alreadyIn(store: store, router: router)
        } else {
            SetupModel.shared.open(url)
        }
    }

    /// Invite links that came while the household was opening.
    private static var waitingLinks: [URL] = []

    /// An invite link tapped by someone already in the household: said once, and nothing else happens.
    /// "You're already in the Riveras."
    static func alreadyIn(store: HomeStore, router: Router) {
        router.show(alreadyInWords(store.household?.name))
    }

    nonisolated static func alreadyInWords(_ household: String?) -> String {
        guard let h = household, !h.trimmingCharacters(in: .whitespaces).isEmpty else { return "You're already in this household." }
        return "You're already in \(SetupWords.midSentence(h))."
    }

    /// Takes what the share extension left, if anything (each time the app comes to the front, and on the inbox
    /// link).
    static func takeInbox(store: HomeStore, router: Router) {
        let files = IncomingShare.take()
        guard !files.isEmpty else { return }
        route(files, store: store, router: router)
    }

    /// What came while the household was still opening (the app just launched): routed once it's open.
    private static var waiting: [URL] = []

    /// Routes what came while the household was opening, now that it's open (AppModel's launch).
    static func householdOpened(store: HomeStore, router: Router) {
        let urls = waiting
        waiting = []
        if !urls.isEmpty { route(urls, store: store, router: router) }
        let links = waitingLinks
        waitingLinks = []
        for link in links { openWeb(link, store: store, router: router) }
    }

    private static func route(_ urls: [URL], store: HomeStore, router: Router) {
        if store.phase == .opening {
            waiting += urls
            return
        }
        // A household this phone belongs to, past setup, and not a family screen: the tabs are where these go.
        guard store.phase == .member, !store.setupUnderway, !ScreenMode.isOn(store) else {
            IncomingShare.discard(urls)
            return
        }
        switch IncomingShare.route(urls) {
        case .csv(let csv) where store.deviceApps.settings.contains(.contacts):
            IncomingShare.discard(urls.filter { $0 != csv })
            router.sheet = .sharedCSV(csv)
        case .photos(let photos) where store.deviceApps.settings.contains(.photos):
            IncomingShare.discard(urls.filter { !photos.contains($0) })
            router.sheet = .sharedPhotos(photos)
        default:
            IncomingShare.discard(urls)
        }
    }
}

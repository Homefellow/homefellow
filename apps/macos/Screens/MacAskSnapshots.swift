import SwiftUI

#if DEBUG
/// Ask's pieces for the walk-through (`-HFMacSnapshotExtras 1`), drawn from the preview home with invented lines (the
/// Mac's preview answers no Ask commands): a chat with its trail (found, found nothing, folded), an answer that took
/// too long with Try again, an answer forming with a lookup under way, the chats column, the readiness lines, the
/// For testing rows and Ask about Biscuit.
@MainActor
enum MacAskSnapshots {
    static func capture(store: HomeStore, router: MacRouter, snapshot: (String, CGSize?, AnyView) async -> Void) async {
        let pet = store.lists.animals.first
        let petID = pet?.id ?? "b15c0000000000000000000000000001"
        let petName = pet?.name ?? "Biscuit"
        let today = store.today
        let page = LookedUp(lookup: "entity_page", asked: petName, matched: nil, entity: petID, name: petName, from: nil, to: nil, found: true,
                            args: "{\"name\":\"\(petName)\"}", ms: 4, rows: 12)
        let todos = LookedUp(lookup: "todos", asked: petName, matched: nil, entity: petID, name: petName, from: nil, to: nil, found: true)
        let weekend = LookedUp(lookup: "whats_on", asked: "this weekend", matched: nil, entity: nil, name: nil, from: today.adding(days: 2),
                               to: today.adding(days: 3), found: false)
        let search = LookedUp(lookup: "search", asked: "flu jab", matched: nil, entity: nil, name: nil, from: nil, to: nil, found: false)
        let days = LookedUp(lookup: "events_between", asked: "tomorrow", matched: nil, entity: nil, name: nil, from: today.adding(days: 1),
                            to: nil, found: true)
        let book = LookedUp(lookup: "address_book", asked: "vet", matched: nil, entity: nil, name: nil, from: nil, to: nil, found: true)
        let at = "2026-11-30T18:02:07.120Z"
        let lines: [ChatLine] = [
            ChatLine(id: "q1", speaker: .person, text: "What's on tomorrow?", at: at, lookedUp: [], ending: nil),
            ChatLine(id: "a1", speaker: .homefellow, text: (1...9).map { "Line \($0) of a longer answer from earlier in the chat, folded once three newer answers came." }.joined(separator: "\n"),
                     at: at, lookedUp: [days], ending: .answered),
            ChatLine(id: "q2", speaker: .person, text: "Who's \(AskWording.possessive(petName)) vet and when is the flu jab?", at: at, lookedUp: [], ending: nil),
            ChatLine(id: "a2", speaker: .homefellow, text: "", at: at, lookedUp: [book, search], ending: .timedOut),
            ChatLine(id: "q3", speaker: .person, text: "When was \(petName) last groomed?", at: at, lookedUp: [], ending: nil),
            ChatLine(id: "a3", speaker: .homefellow, text: "October 3. The next grooming is the week of November 23:\n* book it by November 14\n* the groomer is Paws & Claws",
                     at: at, lookedUp: [page, todos, weekend, search, days, book], ending: .answered, timings: "load 0.0s · read 1.2s · think 3.4s · write 2.1s"),
            ChatLine(id: "q4", speaker: .person, text: "Anything else for this weekend?", at: at, lookedUp: [], ending: nil),
            ChatLine(id: "a4", speaker: .homefellow, text: "", at: at, lookedUp: [weekend], ending: .answered),
        ]
        let open: (LookedUp) -> Void = { _ in }
        let whole = AskChatRules.wholeAnswers(lines)
        func chat(debug: Bool) -> AnyView {
            AnyView(ScrollView {
                VStack(alignment: .leading, spacing: MacSpace.l) {
                    ForEach(Array(lines.enumerated()), id: \.element.id) { n, line in
                        MacAskLineView(line: line, store: store, open: open, folds: !whole.contains(line.id), debug: debug,
                                       modelName: debug ? "Qwen3.5-9B, thinking short" : nil,
                                       question: n > 0 ? lines[n - 1].text : nil)
                        if line.id == "a2" { MacAskTryAgain {} }
                    }
                }
                .padding(MacSpace.l)
                .frame(maxWidth: 720, alignment: .leading)
            }
            .background(MacPalette.sheet))
        }
        await snapshot("ask-chat", CGSize(width: 760, height: 1100), chat(debug: false))
        await snapshot("ask-chat-working-shown", CGSize(width: 760, height: 1300), chat(debug: true))

        await snapshot("ask-answer-forming", CGSize(width: 720, height: 220), AnyView(
            MacAskWorking(lookedUp: [page], running: [weekend], stage: .reading(done: 10, total: 40), partial: "", since: .now.addingTimeInterval(-25),
                          model: nil, today: today, store: store, open: open)
                .padding(MacSpace.l).frame(maxWidth: .infinity, alignment: .leading)))
        await snapshot("ask-hub-waiting", CGSize(width: 720, height: 120), AnyView(
            MacAskHubWorking(since: .now.addingTimeInterval(-30)).padding(MacSpace.l).frame(maxWidth: .infinity, alignment: .leading)))

        let iso = ISO8601DateFormatter()
        let chats = [
            ChatSummary(id: "c1", title: "When was \(petName) last groomed?", startedAt: iso.string(from: .now), lastAt: iso.string(from: .now),
                        about: [ChatAbout(entity: petID, name: petName)], days: true, questions: ["When was \(petName) last groomed?"]),
            ChatSummary(id: "c2", title: "What's on tomorrow?", startedAt: iso.string(from: .now.addingTimeInterval(-86_400)),
                        lastAt: iso.string(from: .now.addingTimeInterval(-86_400)), days: true),
            ChatSummary(id: "c3", title: "Who's the plumber?", startedAt: iso.string(from: .now.addingTimeInterval(-3 * 86_400)),
                        lastAt: iso.string(from: .now.addingTimeInterval(-3 * 86_400))),
            ChatSummary(id: "c4", title: "When is the car's MOT due?", startedAt: iso.string(from: .now.addingTimeInterval(-20 * 86_400)),
                        lastAt: iso.string(from: .now.addingTimeInterval(-20 * 86_400))),
        ]
        await snapshot("ask-chats", CGSize(width: 280, height: 620), AnyView(MacAskChatsColumnShot(chats: chats, search: "", store: store)))
        await snapshot("ask-chats-search-none", CGSize(width: 280, height: 300), AnyView(MacAskChatsColumnShot(chats: chats, search: "biscuits", store: store)))
        await snapshot("ask-chats-empty", CGSize(width: 280, height: 300), AnyView(MacAskChatsColumnShot(chats: [], search: "", store: store)))

        let big = SmallModel.fitting().first(where: { $0.bytes > AskReady.autoDownloadLimitBytes }) ?? SmallModel.all.max { $0.bytes < $1.bytes } ?? ModelDownloader.shared.model
        let small = SmallModel.lookups
        func ready(_ state: DownloadState, wait: AskReadyWait?, keep: Bool, model: SmallModel) -> AnyView {
            AnyView(MacAskReadiness(state: state, wait: wait, keep: keep, model: model, download: {}, cancel: {}, useMobileData: {}, openAskUses: {})
                .padding(MacSpace.l).frame(width: 720, alignment: .leading))
        }
        await snapshot("ask-ready-download", CGSize(width: 720, height: 80), ready(.notStarted, wait: nil, keep: false, model: big))
        await snapshot("ask-ready-progress", CGSize(width: 720, height: 80), ready(.downloading(done: 2_400_000_000, total: big.bytes), wait: .working, keep: true, model: big))
        await snapshot("ask-ready-wifi", CGSize(width: 720, height: 80), ready(.waitingForWiFi, wait: .forWiFi, keep: true, model: big))
        await snapshot("ask-ready-off", CGSize(width: 720, height: 80), ready(.notStarted, wait: nil, keep: false, model: small))

        // The Ask place's welcome as it stands beside the chats (its greeting in Onest under the place's own header),
        // with the line under the starters while the model is offered and while it downloads.
        await snapshot("ask-welcome", CGSize(width: 760, height: 420), AnyView(VStack(spacing: 0) {
            MacAskWelcomeHead(store: store, gloock: false).padding(.bottom, MacSpace.l)
            MacAskStarters(store: store) { _ in }
            MacAskReadiness(state: .notStarted, wait: nil, keep: false, model: big, download: {}, cancel: {}, useMobileData: {}, openAskUses: {},
                            banner: true)
                .padding(.top, MacSpace.s)
            MacAskReadiness(state: .downloading(done: 2_400_000_000, total: big.bytes), wait: .working, keep: true, model: big, download: {},
                            cancel: {}, useMobileData: {}, openAskUses: {}, banner: true)
                .padding(.top, MacSpace.s)
        }
        .frame(maxWidth: MacAskLayout.welcome)
        .padding(MacSpace.l)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(MacPalette.paper)))
        await snapshot("ask-empty", CGSize(width: 720, height: 420), AnyView(MacAskEmptyChat(store: store) { _ in }.padding(MacSpace.l)))
        await snapshot("settings-ask-testing-rows", CGSize(width: 620, height: 220), AnyView(Form { MacAskTestingRows() }.formStyle(.grouped)))
        await snapshot("sheet-ask-about-biscuit", CGSize(width: 640, height: 620), AnyView(MacAskAboutSheet(entityName: petName, store: store, router: router)))
    }
}

/// The chats column with given chats, for the walk-through.
private struct MacAskChatsColumnShot: View {
    let chats: [ChatSummary]
    @State var search: String
    let store: HomeStore
    @State private var searching = 0

    var body: some View {
        MacAskChatsColumn(chats: chats, search: $search, searching: $searching, current: chats.first?.id, store: store,
                          placeName: "on this Mac", choose: { _ in }, delete: { _ in }, openAskUses: {})
    }
}
#endif

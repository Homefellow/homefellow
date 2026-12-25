import SwiftUI

// Ask about one someone or something, from their page's "Ask about Biscuit" (docs/app.md section 15; the iPhone's
// AskAboutSheet): a sheet over the page with a new chat, the household's three questions, and the thing named in the
// question box as a chip with its × (which asks about the whole home instead). The question is sent beginning
// "About Biscuit:" and the model decides the rest. It is the Ask place's own chat (MacAskChat.swift): the trail,
// Try again, a kept question, Carry on and the failure buttons; a chip closes the sheet and opens what it names. It
// always answers on this Mac, never through the home hub. The Mac's own Open in Ask moves the chat
// to the Ask place once a question is asked; Close (Escape) returns to the page.

struct MacAskAboutSheet: View {
    /// What it's about, as a sentence names it: "Biscuit", "the furnace".
    let entityName: String
    let store: HomeStore
    @Bindable var router: MacRouter
    /// In the inspector beside the page (at Large): closing it closes the inspector, and it takes the inspector's
    /// width. Nil as a sheet.
    var onClose: (() -> Void)?

    /// The inspector's pane is sliding out: its toolbar items go at once.
    @Environment(\.macPaneLeaving) private var paneLeaving
    @Environment(\.dismiss) private var dismissSheet
    @Environment(\.openSettings) private var openSettings
    @State private var session = AskSession()
    @State private var dictation = AskDictation(recogniser: OnDeviceSpeech())
    @State private var cantRun = false

    var body: some View {
        VStack(spacing: 0) {
            // As a sheet, its bar: Ask, Open in Ask once asked, Close. In the inspector the window's toolbar over it
            // holds Open in Ask and the inspector's own close, as an event's and a to-do's, and the chat starts at
            // its top.
            if onClose == nil {
                HStack(spacing: MacSpace.xs) {
                    Text("Ask").macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                    Spacer()
                    if session.chat != nil {
                        Button("Open in Ask") { openInAsk() }.buttonStyle(.macPush)
                    }
                    // Every modal's close, at its top trailing corner (Escape too).
                    MacModalClose(escapes: true) { dismiss() }
                }
                .padding(.leading, MacModal.margin)
                .padding(.trailing, MacModal.closeInset)
                .frame(height: MacModal.headHeight + 2)
                .overlay(alignment: .bottom) { MacHairline() }
            }
            if !session.loaded {
                Color.clear
            } else if cantRun {
                cantRunView
            } else {
                MacAskChat(session: session, store: store, router: router, dictation: dictation, named: entityName, leaving: { dismiss() },
                           centresEmpty: onClose == nil)
            }
        }
        .toolbar {
            if let onClose, !paneLeaving {
                ToolbarItemGroup(placement: .primaryAction) {
                    if session.chat != nil {
                        Button { openInAsk() } label: { Image(systemName: "arrow.up.forward.square") }
                            .help("Open in Ask")
                            .accessibilityLabel("Open in Ask")
                    }
                    MacInspectorClose(action: onClose)
                }
            }
        }
        .frame(minWidth: onClose == nil ? 560 : nil, idealWidth: onClose == nil ? 640 : nil,
               minHeight: onClose == nil ? 500 : nil, idealHeight: onClose == nil ? 620 : nil)
        .frame(maxWidth: onClose == nil ? nil : .infinity, maxHeight: onClose == nil ? nil : .infinity)
        // A sheet stands on the paper, as every modal; the inspector is the window's own pane.
        .background(onClose == nil ? MacPalette.paper : MacPalette.sheet)
        .task {
            await session.load(store)
            session.newChat()
            cantRun = MacAskAboutWords.cantRun(model: session.model, fitting: SmallModel.fitting())
            // Read: the inspector's pane may slide in, already filled.
            if onClose != nil { router.paneReady(.ask(entityName)) }
        }
        .onChange(of: AskReadyKeeper.shared.changed) { Task { await session.reloadModel(store) } }
        .onReceive(NotificationCenter.default.publisher(for: .askModelChanged)) { _ in Task { await MacAskSetting.reread(session, store) } }
        .onDisappear { session.pause() }
    }

    /// The chat goes on in the Ask place.
    private func openInAsk() {
        guard let chat = session.chat else { return }
        router.selectedChatID = chat
        router.section = .ask
        dismiss()
    }

    /// Closes the sheet, or the inspector it's in.
    private func dismiss() {
        if let onClose { onClose() } else { dismissSheet() }
    }

    /// Says plainly that this Mac can't run Ask, with the one way on.
    private var cantRunView: some View {
        VStack(alignment: .leading, spacing: MacSpace.m) {
            Text("Ask about your home").macText(.title).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
            Text(MacAskAboutWords.cantRunLine).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            Button("Open Settings") {
                dismiss()
                router.settingsTab = "ask"
                openSettings()
            }
            .buttonStyle(.macPrimary)
            Spacer(minLength: 0)
        }
        .padding(MacSpace.l)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Ask about a page's words. Checked in Tests/MacHomeTests.swift and Tests/MacAskTests.swift.
enum MacAskAboutWords {
    static let cantRunLine = AskWording.cantRun

    /// Can't run here: no model chosen, and none small enough for this Mac's memory.
    static func cantRun(model: AskModelChoice?, fitting: [SmallModel]) -> Bool { model == nil && fitting.isEmpty }

    /// What it's doing, in plain words, never a number: the iPhone's words for the model's stage.
    static func stage(_ stage: AskStage?) -> String {
        AskWording.working(stage, running: [], lookedUp: [], today: Day.today(in: .current))
    }
}

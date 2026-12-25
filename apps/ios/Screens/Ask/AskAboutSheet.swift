import SwiftUI

// Ask about one someone or something, from their page's "Ask about Biscuit" (docs/app.md section 15): a sheet over
// the page with a new chat and the thing named in the question box, as site/page-mock.html draws it. The model
// decides everything, as in the Ask tab; the question only says what it's about. Closing it returns to the page. At
// wide on an iPad it's in the inspector beside the page instead (App/WideShell.swift).

struct AskAboutSheet: View {
    /// What it's about, as the page names it: "Biscuit", "the furnace".
    let name: String
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var systemDismiss
    @Environment(\.inInspector) private var inInspector
    @State private var session = AskSession()
    @State private var dictation = AskDictation(recogniser: AskScreen.recogniser())

    /// Closes the sheet, or the inspector it's shown in.
    private func dismiss() {
        if inInspector { router.closeBeside() } else { systemDismiss() }
    }

    var body: some View {
        NavigationStack {
            Group {
                if !session.loaded {
                    Color.clear
                } else if session.model == nil && SmallModel.fitting().isEmpty {
                    AskCantRun { dismiss(); router.present(.settings) }
                } else {
                    AskChatView(session: session, downloader: ModelDownloader.shared, dictation: dictation, chooseModel: {},
                                named: name, leaving: { dismiss() })
                }
            }
            .sheetBackground()
            .navigationTitle("Ask")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close", systemImage: "xmark") { dismiss() }
                }
            }
        }
        .task {
            await session.load(store)
            session.newChat()
        }
        .onDisappear { session.pause() }
    }
}

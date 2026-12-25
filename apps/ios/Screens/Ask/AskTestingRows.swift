import Speech
import SwiftUI

// Settings → About → For testing, Ask's rows: "Show lookups that found nothing" (on: the trail keeps a dashed chip
// for each; off: only what was found); "Show Ask's working" (in the chat, what the model is doing in numbers,
// where an answer's time went, and the model's name; off, only plain words), Ask's model (the models this iPhone can
// run to choose from, Thinking and Remove download, which a person never sees), the log of Ask's model calls to share
// (AskLog.swift; counts and timings only), and the speed check: three fixed questions against a small built-in
// household, for each model on this iPhone, as shipped and with thinking off, its table written to the log. One model
// is kept on the phone at a time: to measure another, choose it in Ask's model, let it download, and run the check
// again before asking anything (until Ask uses it, the earlier file stays too).

struct AskTestingRows: View {
    @Environment(HomeStore.self) private var store
    @SwiftUI.AppStorage(AskWorking.key) private var showWorking = AskWorking.shownByDefault
    @SwiftUI.AppStorage(AskTrail.showNothingKey) private var showNothing = AskTrail.showNothingByDefault
    @State private var check: (running: Bool, done: Int, total: Int) = (false, 0, 0)
    @State private var present: [SmallModel] = []
    @State private var logThere = false
    @State private var speechEngine = "…"
    @State private var speechAsked = "…"

    var body: some View {
        Group {
            Toggle("Show Ask's working", isOn: $showWorking).tint(Palette.ink)
            Toggle("Show lookups that found nothing", isOn: $showNothing).tint(Palette.ink)
            NavigationLink("Ask's model") { AskModelScreen(downloader: ModelDownloader.shared, forTesting: true) }
                .foregroundStyle(Palette.ink)
            LabeledContent("Asking out loud uses", value: speechEngine).foregroundStyle(Palette.ink)
            LabeledContent("Speech recognition permission", value: speechAsked).foregroundStyle(Palette.ink)
            if logThere {
                ShareLink(item: AskLog.file) {
                    Text("Share the Ask log").foregroundStyle(Palette.ink)
                }
            } else {
                Text("Share the Ask log").foregroundStyle(Palette.ink3)
            }
            Button {
                Task { await run() }
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Run Ask's speed check").foregroundStyle(check.running || present.isEmpty ? Palette.ink3 : Palette.ink)
                    Text(detail).font(.footnote).foregroundStyle(Palette.ink2)
                }
            }
            .disabled(check.running || present.isEmpty)
        }
        .task {
            speechEngine = await OnDeviceSpeech.engine()?.0.rawValue ?? "None on this \(PlatformDevice.word)"
            speechAsked = AskWording.speechPermission(SFSpeechRecognizer.authorizationStatus())
        }
        .task { await watch() }
    }

    private var detail: String {
        if check.running { return "Running: \(check.done) of \(check.total) questions. Keep Homefellow open." }
        if present.isEmpty { return "No model is on this \(PlatformDevice.word) yet." }
        return present.map(\.name).joined(separator: ", ") + ": 3 questions, as shipped and with thinking off. A few minutes."
    }

    private func run() async {
        let files = present.map(\.file)
        let today = store.today
        let folder = ModelDownloader.folder
        _ = try? await store.read { try await $0.askSpeedCheck(files: files, today: today, modelsFolder: folder) }
        check.running = true
    }

    /// Which models are here whole, whether there's a log, and how the check is going: every second while shown.
    private func watch() async {
        while !Task.isCancelled {
            let (here, log) = await Task.detached(priority: .utility) { () -> ([SmallModel], Bool) in
                let fm = FileManager.default
                let here = SmallModel.all.filter { m in
                    let size = (try? fm.attributesOfItem(atPath: ModelDownloader.folder.appendingPathComponent(m.file).path)[.size] as? Int64) ?? nil
                    return size == m.bytes
                }
                return (here, fm.fileExists(atPath: AskLog.file.path))
            }.value
            if here != present { present = here }
            if log != logThere { logThere = log }
            if let s = try? await store.read({ try await $0.askSpeedCheckState() }) {
                if s.running != check.running || s.done != check.done || s.total != check.total { check = s }
            }
            try? await Task.sleep(for: .seconds(1))
        }
    }
}

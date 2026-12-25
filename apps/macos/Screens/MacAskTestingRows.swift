import Speech
import SwiftUI

// Settings › About › For testing, Ask's rows beside "Show Ask's working" (the iPhone's AskTestingRows): "Show lookups
// that found nothing" (on: the trail keeps a dashed chip for each; off: only what was found), "Asking out loud uses"
// (which of Apple's speech modules the mic uses on this Mac, or none) and "Speech recognition permission" (whether
// this app ever asked; SpeechAnalyzer needs only the microphone, so reading it asks nothing).

struct MacAskTestingRows: View {
    @SwiftUI.AppStorage(AskTrail.showNothingKey) private var showNothing = AskTrail.showNothingByDefault
    @State private var engine = "…"
    @State private var asked = "…"

    var body: some View {
        Group {
            Toggle("Show lookups that found nothing", isOn: $showNothing)
            LabeledContent("Asking out loud uses") { Text(engine).foregroundStyle(MacPalette.ink2) }
            LabeledContent("Speech recognition permission") { Text(asked).foregroundStyle(MacPalette.ink2) }
        }
        .task {
            engine = await OnDeviceSpeech.engine()?.0.moduleName ?? "None on this \(PlatformDevice.word)"
            asked = AskWording.speechPermission(SFSpeechRecognizer.authorizationStatus())
        }
    }
}

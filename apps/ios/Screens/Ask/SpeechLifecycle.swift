import SwiftUI

/// An OS permission prompt can temporarily deactivate the scene. Only
/// leaving the app, the current person or the surface ends the listener.
@MainActor
struct SpeechLifecycle: ViewModifier {
    let access: Int
    let check: @MainActor () async -> Void
    let close: @MainActor () async -> Void
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        content
            .task(id: phase) {
                if phase == .background { await close() }
                if phase == .active { await check() }
            }
            .onChange(of: access) { _, _ in Task { await close() } }
            .onDisappear { Task { await close() } }
    }
}

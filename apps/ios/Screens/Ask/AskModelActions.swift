import Foundation

/// Both Settings windows and the background keeper can finish a choice.
/// Only the choice Rust accepted is allowed to retire the previous file.
@MainActor
enum AskModelActions {
    @discardableResult
    static func update(
        _ next: AskModelChoice?, replacing old: AskModelChoice?, store: HomeStore
    ) async throws -> AskModelChoice? {
        try Task.checkCancellation()
        let access = store.accessGeneration
        do {
            return try await store.read { try await $0.setAskModel(next, replacing: old) }
        } catch let refusal as CoreRefusal where refusal.code == .recordChanged {
            // The automatic picker and the visible picker can choose the
            // same ready model. In that case both should show it.
            guard access == store.accessGeneration, let next,
                  try await store.read({ try await $0.askModel() }) == next else { throw refusal }
            return next
        }
    }

    static func use(
        _ target: SmallModel, replacing old: AskModelChoice?, downloader: ModelDownloader, store: HomeStore
    ) async throws -> AskModelChoice {
        guard target == downloader.model, downloader.state == .ready else { throw CancellationError() }
        let next = AskModelChoice.onDevice(file: target.file, thinking: old?.thinking)
        guard let kept = try await update(next, replacing: old, store: store),
              target == downloader.model, downloader.state == .ready, !Task.isCancelled else {
            throw CancellationError()
        }
        downloader.keepOnly(target)
        return kept
    }

    /// Removing a pending replacement leaves the model still in use alone.
    static func remove(_ downloader: ModelDownloader, store: HomeStore) async throws -> AskModelChoice? {
        let target = downloader.model
        var current = try await store.read { try await $0.askModel() }
        guard target == downloader.model else { throw CancellationError() }
        if AskModelFiles.forgetsOnRemove(current: current, file: target.file) {
            current = try await update(nil, replacing: current, store: store)
        }
        guard target == downloader.model, !Task.isCancelled else { throw CancellationError() }
        AskReady.keep = false
        downloader.remove()
        return current
    }

    /// A successful test applies only to the address, model and person
    /// who started it. No polling or warm-up after leaving the form.
    static func test(
        _ candidate: AskModelChoice, replacing old: AskModelChoice?, store: HomeStore,
        current: () -> Bool
    ) async throws -> (model: AskModelChoice, seconds: Double) {
        let access = store.accessGeneration
        let id = try await store.read { try await $0.startAskModelTest(candidate, modelsFolder: nil) }
        for _ in 0..<600 {
            try await Task.sleep(for: .milliseconds(200))
            guard current(), access == store.accessGeneration else { throw CancellationError() }
            guard let seconds = try await store.read({ try await $0.askModelTestResult(id) }) else { continue }
            guard current(), access == store.accessGeneration,
                  let kept = try await update(candidate, replacing: old, store: store) else { throw CancellationError() }
            if current() {
                _ = try? await store.read { [today = store.today] in
                    try await $0.askWarm(today: today, modelsFolder: ModelDownloader.folder)
                }
            }
            guard current(), access == store.accessGeneration else { throw CancellationError() }
            return (kept, seconds)
        }
        throw CoreRefusal(code: .askTooSlow, message: "Model test timed out", mailboxSaid: nil, looksLike: nil)
    }
}

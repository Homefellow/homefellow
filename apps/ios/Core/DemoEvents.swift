import Foundation

#if DEBUG
/// Lightweight debug-only JSONL event stream for automated demo capture and UI test harnesses.
///
/// Activated only when launched with `-HFDemoEvents YES` (or `-HFDemoEventsPath /path/to/events.jsonl`).
/// Writes one JSON line per app lifecycle/navigation/mutation/sync milestone to
/// `Application Support/org.homefellow.app/demo-events.jsonl` (beside `ask-log.jsonl`), giving capture and test
/// drivers exact millisecond timestamps without OCR guesswork. Completely compiled out of Release builds.
enum DemoEvents {
    private static let lock = NSLock()
    private static var initialized = false

    static var isEnabled: Bool {
        let d = UserDefaults.standard
        if d.bool(forKey: "HFDemoEvents") { return true }
        if let path = d.string(forKey: "HFDemoEventsPath"), !path.isEmpty { return true }
        return false
    }

    static var fileURL: URL {
        if let custom = UserDefaults.standard.string(forKey: "HFDemoEventsPath"), !custom.isEmpty {
            return URL(fileURLWithPath: custom)
        }
        return AppStorage.root.appendingPathComponent("demo-events.jsonl")
    }

    /// Appends one JSONL event line if `-HFDemoEvents` is enabled. Safe from any thread; never throws.
    static func emit(_ event: String, detail: [String: Any] = [:]) {
        guard isEnabled else { return }
        let ts = (Date.now.timeIntervalSince1970 * 1000.0).rounded() / 1000.0
        var payload: [String: Any] = [
            "ts": ts,
            "pid": Int(ProcessInfo.processInfo.processIdentifier),
            "event": event,
        ]
        if !detail.isEmpty {
            payload["detail"] = detail
        }
        guard let data = try? JSONSerialization.data(withJSONObject: payload, options: [.sortedKeys]),
              var line = String(data: data, encoding: .utf8) else { return }
        line.append("\n")
        let bytes = Data(line.utf8)

        lock.lock()
        defer { lock.unlock() }
        let url = fileURL
        let fm = FileManager.default
        if !initialized {
            initialized = true
            try? fm.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try? Data().write(to: url, options: .atomic)
        }
        if !fm.fileExists(atPath: url.path) {
            try? bytes.write(to: url, options: .atomic)
            return
        }
        if let handle = try? FileHandle(forWritingTo: url) {
            defer { try? handle.close() }
            _ = try? handle.seekToEnd()
            try? handle.write(contentsOf: bytes)
        }
    }

    /// Debug-only real-core seed / E2EE join bootstrap for single-device and dual-device sync demos & harnesses:
    /// - `-HFResetHousehold YES` resets the local test copy first. On Mac only a prior seed is disposable.
    /// - `-HFSeedMailbox <url>` seeds the Riveras through the real Rust core (plus optional `-HFSeedAllApps YES`
    ///   for Lists & Chores and `-HFWriteInvite <path>` to export an encrypted adult invite for a second device).
    /// - `-HFJoinInvite <pathOrInvite>` joins an existing household (waiting for the invite file if a path),
    ///   syncs down encrypted entries from the mailbox, and binds to `-HFJoinName` (default `"Jo"`).
    @MainActor
    static func prepareDebugHousehold(_ store: HomeStore) async {
        let d = UserDefaults.standard
        if d.bool(forKey: "HFResetHousehold") {
            #if os(macOS)
            // Debug can share the installed app's identity. Never interpret a launch
            // argument as confirmation for an existing home or an interrupted reset.
            guard store.demoResetPending, await MacDemoFixture.prepareForSeed(store) else {
                emit("reset_refused")
                return
            }
            store.demoResetPending = false
            emit("reset_ready")
            #else
            if case let .failed(problem) = store.phase {
                await store.resetLocalHouseholdAfterFailure(problem)
            } else {
                _ = await store.resetOpenCopy(access: store.accessGeneration)
            }
            #endif
        }

        if let mailbox = d.string(forKey: "HFSeedMailbox"), !mailbox.isEmpty, store.phase == .notSetUp {
            do {
                try await RiverasSeed.run(store, mailbox: mailbox)
                #if os(macOS)
                guard let fixture = MacDemoFixture(store.status), let folder = store.core.runner.folder else { return }
                try fixture.record(in: folder)
                #endif
                if d.bool(forKey: "HFSeedAllApps") {
                    // Every write must succeed. A refused one ends the seed, so a demo never starts with items missing.
                    _ = try await store.core.setHouseholdApp(.lists, enabled: true)
                    _ = try await store.core.setHouseholdApp(.chores, enabled: true)
                    _ = try await store.core.addListItems(["Milk", "Sourdough bread", "Biscuit treats"], to: nil)
                    let people = try await store.core.homeLists().people
                    let eli = people.first(where: { $0.name == "Eli" })?.id
                    let nora = people.first(where: { $0.name == "Nora" })?.id
                    let kids = [eli, nora].compactMap { $0 }
                    if !kids.isEmpty {
                        _ = try await store.core.addChore(NewChore(title: "Make your bed", icon: "bed", days: 127, stars: 1, forWhom: kids))
                        if let eli {
                            _ = try await store.core.addChore(NewChore(title: "Feed Biscuit", icon: "bowl", days: 127, stars: 1, forWhom: [eli]))
                            _ = try await store.core.addReward(NewReward(title: "Movie night", icon: "film", stars: 15, child: eli))
                        }
                        if let nora {
                            _ = try await store.core.addReward(NewReward(title: "Ice cream", icon: "treat", stars: 10, child: nora))
                        }
                        _ = try await store.core.addReward(NewReward(title: "Zoo trip", icon: "park", stars: 40, child: nil))
                    }
                    _ = try await store.core.sync()
                    await store.refresh()
                    await store.noteChanged()
                }
                if let inviteOut = d.string(forKey: "HFWriteInvite"), !inviteOut.isEmpty {
                    let (invite, _) = try await store.core.invite(adult: true, copy: true)
                    _ = try? await store.core.sync()
                    let outURL = URL(fileURLWithPath: inviteOut)
                    try? FileManager.default.createDirectory(at: outURL.deletingLastPathComponent(), withIntermediateDirectories: true)
                    try Data(invite.utf8).write(to: outURL, options: .atomic)
                }
                emit("seeded_ready", detail: ["mailbox": mailbox])
            } catch {
                NSLog("Homefellow DemoEvents seed failed: %@", String(describing: error))
                emit("seed_failed", detail: ["error": String(describing: error)])
            }
        }

        if let joinArg = d.string(forKey: "HFJoinInvite"), !joinArg.isEmpty, store.phase == .notSetUp {
            do {
                var inviteText = joinArg.trimmingCharacters(in: .whitespacesAndNewlines)
                if inviteText.hasPrefix("/") {
                    let url = URL(fileURLWithPath: inviteText)
                    inviteText = ""
                    for _ in 0..<80 {
                        if let raw = try? String(contentsOf: url, encoding: .utf8) {
                            let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !trimmed.isEmpty { inviteText = trimmed; break }
                        }
                        try? await Task.sleep(for: .milliseconds(250))
                    }
                }
                guard !inviteText.isEmpty else { return }
                let personName = d.string(forKey: "HFJoinName")?.trimmingCharacters(in: .whitespacesAndNewlines).nilIfEmpty ?? "Jo"
                let deviceName = d.string(forKey: "HFJoinDevice")?.trimmingCharacters(in: .whitespacesAndNewlines).nilIfEmpty ?? "\(personName)'s device"
                _ = try await store.core.join(invite: inviteText, deviceName: deviceName, deviceType: PlatformDevice.coreDeviceType)
                var personID: RowID?
                for _ in 0..<40 {
                    _ = try? await store.core.sync()
                    if let lists = try? await store.core.homeLists(), lists.people.count >= 2 {
                        personID = lists.people.first(where: { $0.name.caseInsensitiveCompare(personName) == .orderedSame })?.id
                        break
                    }
                    try? await Task.sleep(for: .milliseconds(350))
                }
                if let personID {
                    _ = try? await store.core.setDevicePerson(personID, newName: nil)
                } else {
                    _ = try? await store.core.setDevicePerson(nil, newName: personName)
                }
                _ = try? await store.core.sync()
                await store.refresh()
                store.finishSetup()
                await store.noteChanged()
                emit("joined_ready", detail: ["device": deviceName, "person": personName])
            } catch {
                NSLog("Homefellow DemoEvents join failed: %@", String(describing: error))
            }
        }
    }
}

private extension String {
    var nilIfEmpty: String? { isEmpty ? nil : self }
}
#endif

import Foundation
import XCTest
@testable import Homefellow

// Opt-in live end-to-end tests for the native macOS app (skipped cleanly during normal unit runs unless
// activated via TEST_RUNNER_HF_LIVE_* environment variables):
// 1. `testLiveMetalAsk`: Runs real embedded Metal llama.cpp inference inside macOS HomefellowFFI against a
//    downloaded GGUF (e.g. Qwen3.5-27B or Homefellow Ask 0.8B), verifying warm-up, tool calls, answers, and timings.
// 2. `testLiveSyncWithSimulator`: Joins a real household started by the live iPhone/iPad Simulator through a
//    local `homefellow-mailbox`, verifies E2EE sync down, writes changes from macOS, and verifies round-trip
//    sync back from the Simulator.

final class MacLiveInteropTests: XCTestCase {
    private var env: [String: String] { ProcessInfo.processInfo.environment }

    func testLiveMetalAsk() async throws {
        guard let modelsDirPath = env["HF_LIVE_ASK_DIR"], !modelsDirPath.isEmpty,
              let modelFile = env["HF_LIVE_ASK_MODEL"], !modelFile.isEmpty,
              let mailbox = env["HF_LIVE_MAILBOX"], !mailbox.isEmpty else {
            throw XCTSkip("Set HF_LIVE_ASK_DIR, HF_LIVE_ASK_MODEL, and HF_LIVE_MAILBOX to run live Metal Ask")
        }

        let modelsDir = URL(fileURLWithPath: modelsDirPath, isDirectory: true)
        let modelPath = modelsDir.appendingPathComponent(modelFile)
        XCTAssertTrue(FileManager.default.fileExists(atPath: modelPath.path), "Model missing at \(modelPath.path)")

        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("hf-mac-live-ask-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tmp) }

        let runner = try TempRustRunner(folder: tmp)
        let core = Core(runner: runner)
        let today = Day.today(in: .current)

        // 1. Start a fresh household with realistic Riveras entities + details
        _ = try await core.startHousehold(
            mailbox: mailbox,
            household: "The Riveras",
            yourName: "Sam",
            deviceName: "Sam's Mac",
            timeZone: "America/Chicago",
            weekStarts: "sunday"
        )
        _ = try await core.addEntity(NewEntity(name: "Jo", picture: nil, fields: .person(PersonFields(role: .set("adult"), livesHere: .set(true)))))
        _ = try await core.addEntity(NewEntity(name: "Nora", picture: nil, fields: .person(PersonFields(role: .set("child"), livesHere: .set(true)))))
        let biscuit = try await core.addEntity(NewEntity(name: "Biscuit", picture: nil, fields: .animal(AnimalFields(kind: .set("dog"), breed: .set("Golden Retriever")))))
        let vet = try await core.addEntity(NewEntity(name: "Paws & Claws", picture: nil, fields: .provider(ProviderFields(does: .set("vet"), phone: .set("555-0142")))))
        _ = try await core.addUse(entity: biscuit.id, provider: vet.id, job: "vet")
        let furnace = try await core.addEntity(NewEntity(name: "Furnace", picture: nil, fields: .appliance(ApplianceFields(kind: .set("furnace"), make: .set("Carrier"), location: .set("Basement")))))
        _ = try await core.setDetail(furnace.id, key: "filter_size", value: .text("20x25x1 MERV 11"))
        _ = try await core.addTodo(NewTodo(title: "Pick up Biscuit's heartworm meds", about: [biscuit.id]))

        // 2. Select on-device GGUF and warm up Metal model
        _ = try await core.setAskModel(.onDevice(file: modelFile, thinking: nil))
        let warmStart = ContinuousClock.now
        let warming = try await core.askWarm(today: today, modelsFolder: modelsDir)
        print("[LIVE-ASK] model=\(modelFile) warmingStarted=\(warming)")

        // Helper to ask one question and poll askStep until done
        func askQuestion(_ q: String) async throws -> ChatLine {
            let t0 = ContinuousClock.now
            let chatID = try await core.ask(q, in: nil)
            while true {
                let progress = try await core.askStep(chatID, today: today, modelsFolder: modelsDir)
                switch progress {
                case .working(_, _, _, _):
                    try await Task.sleep(for: .milliseconds(150))
                case .done(let line):
                    let elapsed = ContinuousClock.now - t0
                    let lookups = line.lookedUp.map { "\($0.lookup)(\($0.name ?? $0.asked ?? ""))" }.joined(separator: ", ")
                    print("[LIVE-ASK] Q: \(q)")
                    print("[LIVE-ASK] A (\(elapsed)): \(line.text)")
                    print("[LIVE-ASK] Lookups: [\(lookups)] | Ending: \(line.ending?.rawValue ?? "nil") | Timings: \(line.timings ?? "none")")
                    return line
                }
            }
        }

        let a1 = try await askQuestion("Who is Biscuit's vet?")
        XCTAssertEqual(a1.ending, .answered, "Q1 should answer cleanly (got \(String(describing: a1.ending)))")
        XCTAssertFalse(a1.lookedUp.isEmpty, "Q1 should use real core lookups")
        XCTAssertTrue(a1.text.localizedCaseInsensitiveContains("Paws"), "Expected 'Paws & Claws' in answer: \(a1.text)")

        let a2 = try await askQuestion("What furnace filter size do we use?")
        XCTAssertEqual(a2.ending, .answered, "Q2 should answer cleanly (got \(String(describing: a2.ending)))")
        XCTAssertFalse(a2.lookedUp.isEmpty, "Q2 should use real core lookups")
        XCTAssertTrue(a2.text.localizedCaseInsensitiveContains("20x25x1"), "Expected '20x25x1' in answer: \(a2.text)")

        print("[LIVE-ASK] Total elapsed since warm start: \(ContinuousClock.now - warmStart)")

        // Release model cleanly and inspect ask-log.jsonl telemetry if written
        try? await core.askReleaseModel()
        let logURL = modelsDir.deletingLastPathComponent().appendingPathComponent("ask-log.jsonl")
        if let logText = try? String(contentsOf: logURL, encoding: .utf8) {
            let tail = logText.split(separator: "\n").suffix(4).joined(separator: "\n")
            print("[LIVE-ASK] ask-log.jsonl tail:\n\(tail)")
        }
    }

    func testLiveSyncWithSimulator() async throws {
        guard let inviteRaw = env["HF_LIVE_SYNC_INVITE"], !inviteRaw.isEmpty,
              let macTodoTitle = env["HF_LIVE_SYNC_MAC_TODO"], !macTodoTitle.isEmpty,
              let expectIosTodo = env["HF_LIVE_SYNC_EXPECT_IOS_TODO"], !expectIosTodo.isEmpty,
              let signalFile = env["HF_LIVE_SYNC_SIGNAL_FILE"], !signalFile.isEmpty,
              let phase2File = env["HF_LIVE_SYNC_PHASE2_FILE"], !phase2File.isEmpty else {
            throw XCTSkip("Set HF_LIVE_SYNC_* env vars to run live macOS <-> Simulator E2EE sync test")
        }

        let invite = InviteLink(inviteRaw)?.invite ?? inviteRaw
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("hf-mac-live-sync-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tmp) }

        let runner = try TempRustRunner(folder: tmp)
        let core = Core(runner: runner)
        let today = Day.today(in: .current)

        // 1. Join the household started by the iPhone/iPad Simulator
        let joined = try await core.join(invite: invite, deviceName: "Jo's Mac")
        XCTAssertEqual(joined.state.rawValue, "member", "Mac should join household as member")
        _ = try await core.setDevicePerson(nil, newName: "Jo")
        print("[LIVE-SYNC] Mac joined household as Jo")

        // 2. Sync down from the real local mailbox until the Riveras arrive from the Simulator
        var lists = try await core.homeLists()
        for _ in 0..<30 {
            let s = try await core.sync()
            lists = try await core.homeLists()
            if lists.people.count >= 4 && !lists.animals.isEmpty {
                print("[LIVE-SYNC] Synced down from Simulator (received=\(s.received.count), people=\(lists.people.map(\.name)), animals=\(lists.animals.map(\.name)))")
                break
            }
            try await Task.sleep(for: .milliseconds(500))
        }
        XCTAssertGreaterThanOrEqual(lists.people.count, 4, "Expected Riveras people from Simulator: \(lists.people.map(\.name))")
        XCTAssertTrue(lists.people.contains { $0.name == "Sam" })
        XCTAssertTrue(lists.people.contains { $0.name == "Nora" })
        XCTAssertTrue(lists.animals.contains { $0.name == "Biscuit" })

        // 3. Make changes on macOS (to-do + list item + entity note) and sync UP to the mailbox
        _ = try await core.addTodo(NewTodo(title: macTodoTitle))
        _ = try await core.addListItems(["Sourdough bread (from Mac)"], to: nil)
        if let biscuit = lists.animals.first(where: { $0.name == "Biscuit" }) {
            _ = try await core.addNote(biscuit.id, on: today, text: "Mac checkup note: 42 lbs")
        }
        let pushed = try await core.sync()
        print("[LIVE-SYNC] Mac pushed changes to mailbox (sent=\(pushed.sent.count))")
        XCTAssertGreaterThan(pushed.sent.count, 0, "Mac should send encrypted entries to mailbox")

        // 4. Signal the orchestrator so the Simulator verifies Mac's to-do and adds its own to-do back
        try Data("mac-synced\n".utf8).write(to: URL(fileURLWithPath: signalFile))

        // 5. Wait for the Simulator to add its to-do and push to the mailbox
        var phase2Ready = false
        for _ in 0..<240 {
            if FileManager.default.fileExists(atPath: phase2File) {
                phase2Ready = true
                break
            }
            try await Task.sleep(for: .milliseconds(500))
        }
        XCTAssertTrue(phase2Ready, "Timed out waiting for Simulator phase 2 signal")

        // 6. Sync down on macOS and verify the Simulator's new to-do arrived and decrypted
        var arrived = false
        for _ in 0..<40 {
            _ = try await core.sync()
            let todos = try await core.due(today: today)
            if todos.contains(where: { $0.title == expectIosTodo }) {
                arrived = true
                print("[LIVE-SYNC] Mac received Simulator to-do: '\(expectIosTodo)'")
                break
            }
            try await Task.sleep(for: .milliseconds(500))
        }
        XCTAssertTrue(arrived, "Simulator to-do '\(expectIosTodo)' never arrived on Mac")
    }
}

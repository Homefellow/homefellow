import XCTest
@testable import Homefellow

/// Verifies `VoiceModels.swift`, `VoiceCalls.swift`, and the bundled `assets/lists/voice_models.json`.
final class VoiceCallsTests: XCTestCase {
    private final class CapturingRunner: CoreRunner, @unchecked Sendable {
        let folder: URL? = nil
        var sent: [[String: Any]] = []
        var reply: String = #"{"ok":true}"#

        func run(_ json: Data) async -> Data {
            if let obj = try? JSONSerialization.jsonObject(with: json) as? [String: Any] {
                sent.append(obj)
            }
            return Data(reply.utf8)
        }
    }

    func testBundledVoiceModelsCatalogDecodesCleanly() throws {
        let models = VoiceModelEntry.bundled
        XCTAssertFalse(models.isEmpty, "assets/lists/voice_models.json must be bundled in the app")
        let roles = Set(models.map(\.role))
        XCTAssertEqual(roles, Set(VoiceRole.allCases))

        let pocket = try XCTUnwrap(models.first { $0.id == "pocket-tts-int8" })
        XCTAssertEqual(pocket.role, .tts)
        XCTAssertTrue(pocket.recommended)
        XCTAssertTrue((pocket.voices ?? []).contains { $0.id == "alba" })
        XCTAssertTrue((pocket.voices ?? []).contains { $0.id == "marius" })
    }

    func testVoiceCallsEncodeAndDecodeWireFormat() async throws {
        let runner = CapturingRunner()
        let core = Core(runner: runner)

        runner.reply = #"""
        {
          "ok": true,
          "models": [],
          "voices": [{"id": "alba", "name": "Alba", "line": "Warm and steady"}],
          "plan": {
            "vad_id": "silero-vad-v5",
            "kws_id": "sherpa-kws-zipformer-en",
            "stt_id": "moonshine-base-en",
            "tts_id": "pocket-tts-int8",
            "tts_strategy": "on_device",
            "sequential_unload": false,
            "total_download_bytes": 229543914
          }
        }
        """#
        let cat = try await core.voiceCatalog(platform: "ios", memoryBytes: 6_000_000_000)
        XCTAssertEqual(runner.sent.last?["do"] as? String, "voice_catalog")
        XCTAssertEqual(cat.plan?.ttsId, "pocket-tts-int8")
        XCTAssertEqual(cat.plan?.ttsStrategy, .onDevice)
        XCTAssertEqual(cat.voices.first?.id, "alba")

        runner.reply = #"""
        {
          "ok": true,
          "settings": {
            "read_aloud": "always",
            "voice_id": "marius",
            "speech_rate": 1.1,
            "wake_word_enabled": true,
            "wake_phrase": "Hey Homefellow",
            "auto_send_on_pause": true,
            "follow_up_window_secs": 8
          }
        }
        """#
        var custom = VoiceSettings.defaults
        custom.readAloud = .always
        custom.voiceId = "marius"
        custom.speechRate = 1.1
        custom.wakeWordEnabled = true
        custom.followUpWindowSecs = 8

        let saved = try await core.setVoiceSettings(custom)
        XCTAssertEqual(runner.sent.last?["do"] as? String, "set_voice_settings")
        XCTAssertEqual(saved.voiceId, "marius")
        XCTAssertEqual(saved.readAloud, .always)
        XCTAssertTrue(saved.wakeWordEnabled)

        runner.reply = #"{"ok": true, "keyterms": ["Sam", "Nora", "Biscuit"]}"#
        let terms = try await core.voiceKeyterms()
        XCTAssertEqual(terms, ["Sam", "Nora", "Biscuit"])

        runner.reply = #"{"ok": true, "cleaned": "Biscuit was groomed March 12.", "chunks": ["Biscuit was groomed March 12."]}"#
        let spoken = try await core.voicePrepareSpoken("**Biscuit** was groomed March 12.", finish: true)
        XCTAssertEqual(spoken.chunks, ["Biscuit was groomed March 12."])
        XCTAssertNil(runner.sent.last?["previous"])
        _ = try await core.voicePrepareSpoken("Biscuit was groomed March 12.", previous: "Biscuit was")
        XCTAssertEqual(runner.sent.last?["previous"] as? String, "Biscuit was")
    }

    func testVoicePackPlannerResolvesEntriesAndProgressCopy() {
        let catalog = VoiceModelEntry.bundled
        let plan = VoicePlan(
            vadId: "silero-vad-v5",
            kwsId: "sherpa-kws-zipformer-en",
            sttId: "moonshine-base-en",
            ttsId: "pocket-tts-int8",
            ttsStrategy: .onDevice,
            sequentialUnload: false,
            totalDownloadBytes: 229_543_914
        )
        let entries = VoicePackPlanner.entries(for: plan, in: catalog)
        XCTAssertEqual(entries.map(\.id), ["silero-vad-v5", "sherpa-kws-zipformer-en", "moonshine-base-en", "pocket-tts-int8"])

        let fullMissing = VoicePackPlanner.missingBytes(entries: entries, installedIds: [])
        XCTAssertGreaterThan(fullMissing, 200_000_000)

        let afterTwo = VoicePackPlanner.missingBytes(entries: entries, installedIds: ["silero-vad-v5", "sherpa-kws-zipformer-en"])
        XCTAssertLessThan(afterTwo, fullMissing)
        XCTAssertEqual(VoicePackPlanner.missingBytes(entries: entries, installedIds: Set(entries.map(\.id))), 0)

        let dlLine = VoicePackPlanner.statusLine(
            state: .downloading(itemIndex: 2, itemCount: 4, currentName: "Moonshine Base", doneBytes: 50_000_000, totalBytes: 230_000_000),
            missingBytes: afterTwo,
            deviceWord: "iPhone"
        )
        XCTAssertEqual(dlLine, "Downloading 2 of 4: Moonshine Base (50 of 230 MB)")
        XCTAssertEqual(
            VoicePackPlanner.statusLine(state: .ready, missingBytes: 0, deviceWord: "iPhone"),
            "Voice is ready on this iPhone"
        )
    }
}

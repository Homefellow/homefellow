import XCTest
@testable import Homefellow

/// Verifies `SmallModel.all` and its recommendation rules stay in exact sync with the canonical
/// `assets/lists/models.json` catalog bundled in the app.
final class AskModelsCatalogTests: XCTestCase {
    private struct Catalog: Decodable {
        struct Entry: Decodable {
            let id: String
            let name: String
            let file: String
            let bytes: Int64
            let sha256: String
            let sizeWords: String
            let line: String
            let notice: String
            let memoryNeeded: UInt64
            let canThink: Bool
            let recommended: Bool
            let platforms: [String]?
            let url: String?
        }
        let models: [Entry]
    }

    func testSmallModelsMatchBundledCatalog() throws {
        let url = try XCTUnwrap(Bundle.main.url(forResource: "models", withExtension: "json"),
                                "assets/lists/models.json must be bundled in Homefellow.app")
        let data = try Data(contentsOf: url)
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let catalog = try decoder.decode(Catalog.self, from: data)

        XCTAssertEqual(SmallModel.all.count, catalog.models.count, "model count must match assets/lists/models.json")

        let byFile = Dictionary(uniqueKeysWithValues: SmallModel.all.map { ($0.file, $0) })
        XCTAssertEqual(byFile.count, SmallModel.all.count, "SmallModel.all must have unique filenames")

        for entry in catalog.models {
            let model = try XCTUnwrap(byFile[entry.file], "missing SmallModel for \(entry.file)")
            XCTAssertEqual(model.name, entry.name, "name mismatch for \(entry.id)")
            XCTAssertEqual(model.file, entry.file, "file mismatch for \(entry.id)")
            XCTAssertEqual(model.bytes, entry.bytes, "byte size mismatch for \(entry.id)")
            XCTAssertEqual(model.sha256, entry.sha256, "SHA-256 mismatch for \(entry.id)")
            XCTAssertEqual(model.sizeWords, entry.sizeWords, "size_words mismatch for \(entry.id)")
            XCTAssertEqual(model.line, entry.line, "line mismatch for \(entry.id)")
            XCTAssertEqual(model.notice, entry.notice, "notice mismatch for \(entry.id)")
            XCTAssertEqual(model.memoryNeeded, entry.memoryNeeded, "memory_needed mismatch for \(entry.id)")
            XCTAssertEqual(model.canThink, entry.canThink, "can_think mismatch for \(entry.id)")
            XCTAssertEqual(model.platforms, entry.platforms, "platforms mismatch for \(entry.id)")
            XCTAssertEqual(model.url, entry.url, "url mismatch for \(entry.id)")
        }

        let iosEntries = catalog.models.filter { $0.platforms == nil || $0.platforms!.contains("ios") }
        let iosRecommended = iosEntries.filter(\.recommended).sorted { $0.memoryNeeded < $1.memoryNeeded }
        XCTAssertFalse(iosRecommended.isEmpty, "at least one iOS model must be marked recommended")
        let smallest = try XCTUnwrap(iosRecommended.first)

        // Each recommended iOS RAM tier selects itself at its exact memory threshold.
        for entry in iosRecommended {
            XCTAssertEqual(SmallModel.forPhone(memory: entry.memoryNeeded)?.file, entry.file,
                           "tier threshold mismatch for \(entry.id)")
        }
        XCTAssertNil(SmallModel.forPhone(memory: smallest.memoryNeeded - 1))
        XCTAssertEqual(SmallModel.fitting(memory: 6_000_000_000).first?.file, SmallModel.standard.file)
        // macOS-only desktop tiers must not appear in iOS fitting results even on high-RAM iPads.
        XCTAssertTrue(SmallModel.fitting(memory: 32_000_000_000).allSatisfy { $0.supportsCurrentPlatform })
        XCTAssertFalse(SmallModel.fitting(memory: 32_000_000_000).contains { $0.catalogId == "homefellow-ask-9b" })
        XCTAssertFalse(SmallModel.fitting(memory: 32_000_000_000).contains { $0.catalogId == "qwen3.5-27b" })
    }
}

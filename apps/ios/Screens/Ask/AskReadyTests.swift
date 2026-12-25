import XCTest
@testable import Homefellow

// When Ask gets itself ready, waits, or leaves things be; and a question asked before it's ready.
final class AskReadyTests: XCTestCase {
    private let file = SmallModel.lookups.file
    private let needed = SmallModel.lookups.bytes + ModelDownloader.spareBytes

    private func next(household: Bool = true, keep: Bool = true, chosen: AskModelChoice? = nil, fits: Bool = true,
                      state: DownloadState = .notStarted, network: AskNetwork = .wifi, free: Int64? = 10_000_000_000) -> AskReadyStep {
        AskReady.next(hasHousehold: household, keep: keep, chosen: chosen, fits: fits, file: file, state: state,
                      network: network, free: free, needed: needed)
    }

    func testItStartsOnWiFiOnceThereIsAHousehold() {
        XCTAssertEqual(next(), .download)
        XCTAssertEqual(next(state: .stopped), .download, "a break carries on")
        XCTAssertEqual(next(state: .waitingForWiFi), .download, "Wi-Fi came back")
        XCTAssertEqual(next(state: .damaged), .download, "a bad file is fetched again")
    }

    func testItWaitsQuietlyAndSaysWhy() {
        XCTAssertEqual(next(network: .mobileOnly), .wait(.forWiFi), "never on mobile data by itself")
        XCTAssertEqual(next(network: .offline), .wait(.forWiFi))
        XCTAssertEqual(next(network: .lowData), .wait(.lowDataMode))
        let short = needed - 1_200_000_000
        XCTAssertEqual(next(free: short), .wait(.room(1_200_000_000)), "leaves 2 GB free after it")
        XCTAssertEqual(next(state: .downloading(done: 1, total: 2)), .wait(.working))
    }

    func testItLeavesThingsBe() {
        XCTAssertEqual(next(household: false), .nothing, "no household yet")
        XCTAssertEqual(next(keep: false), .nothing, "switched off, or the download removed")
        XCTAssertEqual(next(chosen: .address(url: "http://192.0.2.10:11434/v1", model: "m")), .nothing, "Ask points at a computer")
        XCTAssertEqual(next(fits: false), .nothing, "a phone that can run no model")
        XCTAssertEqual(next(chosen: .onDevice(file: file), state: .ready), .nothing, "already in use")
    }

    func testAFileThatIsHereIsUsed() {
        XCTAssertEqual(next(state: .ready), .use)
        XCTAssertEqual(next(chosen: .onDevice(file: SmallModel.standard.file), state: .ready), .use, "another chosen and now here")
    }

    func testAQuestionAskedBeforeItIsReadyIsKept() {
        XCTAssertFalse(AskSession.answersNow(model: nil))
        XCTAssertTrue(AskSession.answersNow(model: .onDevice(file: file)))
        XCTAssertEqual(AskWording.kept, "I'll answer as soon as I'm ready.")
    }

    func testTheLineSaysHowItIsGoing() {
        XCTAssertEqual(AskWording.readiness(state: .downloading(done: 310_000_000, total: 529_296_960), wait: .working, keep: true), "Getting Ask ready… 310 of 529 MB")
        XCTAssertEqual(AskWording.readiness(state: .notStarted, wait: .forWiFi, keep: true), "Waiting for Wi-Fi to get Ask ready")
        XCTAssertEqual(AskWording.readiness(state: .notStarted, wait: .room(1_200_000_000), keep: true), "Not enough room on this \(PlatformDevice.word): free up 1.2 GB to get Ask ready.")
        XCTAssertNil(AskWording.readiness(state: .ready, wait: nil, keep: true))
        XCTAssertEqual(AskWording.readiness(state: .notStarted, wait: nil, keep: false), "Ask is off on this \(PlatformDevice.word). Turn on Keep Ask ready in Ask uses.")
    }

    /// The keeper's events in the order a new phone meets them: what each one decides.
    func testTheKeeperDecidesOnEventsInTurn() {
        // Launch, before setup has made the household: nothing to do, nothing measured.
        XCTAssertEqual(next(household: false, network: .unknown, free: nil), .nothing)
        // The household appears; the network isn't known yet: it waits for Wi-Fi.
        XCTAssertEqual(next(network: .unknown, free: nil), .wait(.forWiFi))
        // The network path says Wi-Fi: about to start, before free space is measured...
        XCTAssertEqual(next(network: .wifi, free: nil), .download)
        // ...then measured (only now): too little room, it waits and says how much.
        XCTAssertEqual(next(network: .wifi, free: needed - 500_000_000), .wait(.room(500_000_000)))
        // The app comes to the front after room was made: it starts.
        XCTAssertEqual(next(network: .wifi, free: needed + 1), .download)
        // Progress isn't an event; a break is: it carries on.
        XCTAssertEqual(next(state: .stopped, network: .wifi), .download)
        // On mobile data mid-way: it waits for Wi-Fi rather than use mobile data.
        XCTAssertEqual(next(state: .waitingForWiFi, network: .mobileOnly), .wait(.forWiFi))
        // The download finishes: the file is used...
        XCTAssertEqual(next(state: .ready), .use)
        // ...and once it's in use there's nothing more to decide: the keeper stops.
        XCTAssertEqual(next(chosen: .onDevice(file: file), state: .ready), .nothing)
        // The switch in Settings turned off after Remove download: nothing comes back by itself.
        XCTAssertEqual(next(keep: false, state: .notStarted), .nothing)
        // Switched back on: it starts again on Wi-Fi.
        XCTAssertEqual(next(keep: true, state: .notStarted), .download)
    }
}

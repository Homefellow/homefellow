import AppKit
import XCTest
@testable import Homefellow

/// Talking with Ask on a Mac (docs/app.md, On a Mac, "Talking with Ask"): when the stage is up, what it shows for
/// each phase of a turn, the answer as it's captioned, what went wrong and what puts it right, and the orb's motion
/// as numbers.
@MainActor
final class MacVoiceTests: XCTestCase {

    func testTheStageIsUpForATurnUnlessTheChatWasChosenOverIt() {
        XCTAssertFalse(MacVoiceLink.stageUp(turnActive: false, chatChosen: false), "resting, or ready for its phrase: the chat is whole")
        XCTAssertTrue(MacVoiceLink.stageUp(turnActive: true, chatChosen: false))
        XCTAssertFalse(MacVoiceLink.stageUp(turnActive: true, chatChosen: true), "Back to chat: the turn carries on in its bar")
        let link = MacVoiceLink()
        XCTAssertFalse(link.stageUp, "no voice yet")
        // The stage has a phase for each phase of a turn, and none while no turn is on.
        XCTAssertEqual(MacVoiceScene.phase(.listening), .listening)
        XCTAssertEqual(MacVoiceScene.phase(.transcribing), .understanding)
        XCTAssertEqual(MacVoiceScene.phase(.thinking), .thinking)
        XCTAssertEqual(MacVoiceScene.phase(.speaking), .speaking)
        XCTAssertNil(MacVoiceScene.phase(.idle))
        XCTAssertNil(MacVoiceScene.phase(.armedWakeWord), "ready for its phrase never takes the screen")
        XCTAssertNil(MacVoiceScene.phase(.error("Couldn't open the microphone (no input device).")), "what went wrong is a card over the question box")
    }

    func testTheStagesWords() {
        XCTAssertEqual(MacVoiceWords.heard(" When was Biscuit last groomed? "), "\u{201C}When was Biscuit last groomed?\u{201D}")
        XCTAssertEqual(MacVoiceWords.say("Hey Homefellow"), "Say \u{201C}Hey Homefellow\u{201D}")
        XCTAssertEqual(MacVoiceWords.listening, "Listening…")
        XCTAssertEqual(MacVoiceWords.understanding, "Understanding…")
        XCTAssertEqual(MacVoiceWords.interrupt, "Speak anytime to interrupt")
        XCTAssertEqual(MacVoiceTurnBar.words(.thinking), "Thinking…")
        XCTAssertEqual(MacVoiceTurnBar.words(.speaking), MacVoiceWords.interrupt)
        XCTAssertEqual(MacAskWelcomeHead.greeting("The Riveras"), "Ask about the Riveras", "the stage's headline while it listens")
    }

    func testAnAnswerIsCaptionedAsItsReadOut() {
        // Marks for bold and lists go; a list's lines become sentences.
        XCTAssertEqual(MacVoiceCaption.words("October 3. The next grooming is the week of **November 23**:\n* book it by November 14\n* the groomer is Paws & Claws"),
                       "October 3. The next grooming is the week of November 23: book it by November 14. the groomer is Paws & Claws.")
        XCTAssertEqual(MacVoiceCaption.words("  \n\n"), "")
        // A short answer is whole; a long one shows its end, from a sentence's start where one is near.
        XCTAssertEqual(MacVoiceCaption.tail("Biscuit was last groomed on October 3."), "Biscuit was last groomed on October 3.")
        let long = String(repeating: "One sentence that goes on for a while here. ", count: 12) + "The newest words."
        let tail = MacVoiceCaption.tail(long)
        XCTAssertLessThanOrEqual(tail.count, MacVoiceCaption.most)
        XCTAssertTrue(tail.hasSuffix("The newest words."), "the newest words are always in sight")
        XCTAssertTrue(tail.hasPrefix("One sentence"), "from the start of a sentence")
        let unbroken = MacVoiceCaption.tail(String(repeating: "word ", count: 100), most: 40)
        XCTAssertTrue(unbroken.hasPrefix("… word"), "else from the start of a word, after an ellipsis")
    }

    func testWhatWentWrongSaysWhatPutsItRight() {
        // The controller's own sentences, by what fixes each.
        XCTAssertEqual(MacVoiceTrouble.kind("Allow microphone access in System Settings to talk to Ask."), .microphone)
        XCTAssertEqual(MacVoiceTrouble.kind("Allow microphone access in System Settings to listen."), .microphone)
        XCTAssertEqual(MacVoiceTrouble.kind("Download the voice pack in Settings first."), .pack)
        XCTAssertEqual(MacVoiceTrouble.kind("Couldn't open the microphone (no input device)."), .other, "the hardware, not the permission")
        XCTAssertEqual(MacVoiceTrouble.kind("Couldn't load the local voice models."), .other)
        XCTAssertEqual(MacVoiceTrouble.microphone.title, "Ask can't hear you yet")
        XCTAssertEqual(MacVoiceTrouble.microphoneSettings?.absoluteString, "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
        XCTAssertTrue(MacVoiceNeedsPack.line(size: "about 230 MB").contains("a download of about 230 MB, once"))
    }

    func testTheOrbsMotion() {
        // Speech's rhythm stays in range and is never flat; each phase has its own size.
        let beats = stride(from: 0.0, to: 6, by: 0.05).map(MacOrbLook.cadence)
        XCTAssertTrue(beats.allSatisfy { (0...1).contains($0) })
        XCTAssertGreaterThan((beats.max() ?? 0) - (beats.min() ?? 0), 0.5)
        XCTAssertLessThan(MacOrbLook.scale(.understanding, level: 0, t: 0), MacOrbLook.scale(.thinking, level: 0, t: 0), "it gathers inward to understand")
        XCTAssertGreaterThan(MacOrbLook.scale(.listening, level: 1, t: 0), MacOrbLook.scale(.listening, level: 0, t: 0), "it swells with the voice it hears")
        XCTAssertGreaterThan(MacOrbLook.glow(.listening, level: 1, t: 0), MacOrbLook.glow(.listening, level: 0, t: 0))
        // The level is followed on a spring: it rises toward what's heard, without leaping, and settles.
        let motion = MacOrbMotion()
        let start = Date(timeIntervalSinceReferenceDate: 1000)
        XCTAssertEqual(motion.follow(0, at: start), 0)
        let first = motion.follow(1, at: start.addingTimeInterval(1.0 / 60))
        XCTAssertGreaterThan(first, 0)
        XCTAssertLessThan(first, 0.2, "no leap in one frame")
        var level = first
        for frame in 2...90 { level = motion.follow(1, at: start.addingTimeInterval(Double(frame) / 60)) }
        XCTAssertEqual(level, 1, accuracy: 0.03)
        // One phase eases into the next over a short moment.
        let phases = MacOrbMotion()
        XCTAssertEqual(phases.phases(.listening, at: start).mix, 1, "nothing to ease from at first")
        let turning = phases.phases(.thinking, at: start.addingTimeInterval(1))
        XCTAssertEqual(turning.from, .listening)
        XCTAssertEqual(turning.to, .thinking)
        XCTAssertEqual(turning.mix, 0)
        XCTAssertEqual(phases.phases(.thinking, at: start.addingTimeInterval(1 + MacOrbLook.turn)).mix, 1, accuracy: 0.001)
    }

    func testTheStagesMeasures() {
        // The orb's canvas is about half the stage's shorter side, within bounds.
        XCTAssertEqual(MacVoiceStageLook.orb(in: CGSize(width: 1020, height: 800)), 416)
        XCTAssertEqual(MacVoiceStageLook.orb(in: CGSize(width: 680, height: 640)), 333)
        XCTAssertEqual(MacVoiceStageLook.orb(in: CGSize(width: 360, height: 620)), 240, "the inspector: never a speck")
        XCTAssertEqual(MacVoiceStageLook.orb(in: CGSize(width: 2400, height: 1400)), 460)
        XCTAssertEqual(MacVoiceStageLook.measure, 560)
        // The stage fits the window at its least: the orb, its words and its buttons.
        let least = CGSize(width: MacWindowBounds.least.width - MacShellView.sidebarWidth, height: MacWindowBounds.least.height)
        let orb = MacVoiceStageLook.orb(in: least)
        XCTAssertLessThanOrEqual(least.height * MacVoiceStageLook.drop + orb * (1 - MacVoiceStageLook.tuck) + MacVoiceStageLook.words(in: least)
                                 + MacVoiceDockStyle.height + 2 * MacSpace.xl, least.height)
    }
}

import SwiftUI
import UIKit

// Settings' About: which build this is, so whoever holds the phone can tell a staging build from any other (the
// label, "staging", is baked in by ios/release-app.sh as HFBuildLabel). It shows no address: the one this device keeps
// up to date through is only in what Copy diagnostics copies (docs/app.md section 20, About).

struct AboutRows: View {
    @Environment(HomeStore.self) private var store

    var body: some View {
        LabeledContent("Version", value: AboutRows.version)
            // Seven taps show For testing (App/ForTesting.swift).
            .modifier(ForTestingTaps())
        LabeledContent("Build", value: AboutRows.info("CFBundleVersion") ?? "")
        // When this device last caught up with the household.
        LabeledContent("Last caught up", value: AboutRows.lastCaughtUp(store.lastCaughtUp, connection: store.connection))
        Button(copied ? "Copied" : "Copy diagnostics") { Task { await copyDiagnostics() } }
            .foregroundStyle(Palette.ink)
            .accessibilityHint(AboutRows.diagnosticsLine)
    }

    @State private var copied = false

    /// Under Copy diagnostics, as its hint: what it holds, and what it never does.
    static let diagnosticsLine = "Has the version, the address this \(PlatformDevice.word) keeps up to date through, how many phones and tablets, and when this one last caught up. Never the recovery code or anything about your family."

    /// "5 minutes ago", "Not yet", or the connection's own words when it isn't connected.
    static func lastCaughtUp(_ at: Date?, connection: Connection, now: Date = .now) -> String {
        if connection == .notConnected, let words = connection.words { return words }
        guard let at else { return "Not yet" }
        if now.timeIntervalSince(at) < 60 { return "Just now" }
        return at.formatted(.relative(presentation: .named, unitsStyle: .wide))
    }

    /// The text copied: nothing about the family, only how this device stands.
    static func diagnostics(version: String, build: String, address: String, role: String, familyScreen: Bool, devices: Int, lastCaughtUp: String) -> String {
        [
            "Homefellow \(PlatformDevice.word) diagnostics",
            "Version: \(version) (\(build))",
            "Keeps up to date through: \(address)",
            "Role: \(role)",
            "Family screen: \(familyScreen ? "on" : "off")",
            "Devices known: \(devices)",
            "Last caught up: \(lastCaughtUp)",
        ].joined(separator: "\n")
    }

    private func copyDiagnostics() async {
        let devices = ((try? await store.read { try await $0.devices() }) ?? []).filter { $0.removedAt == nil }.count
        UIPasteboard.general.string = Self.diagnostics(version: Self.version, build: Self.info("CFBundleVersion") ?? "", address: addressHost,
                                                       role: store.status?.role ?? "none", familyScreen: store.status?.familyScreen == true,
                                                       devices: devices, lastCaughtUp: Self.lastCaughtUp(store.lastCaughtUp, connection: store.connection))
        Haptics.success()
        copied = true
        try? await Task.sleep(for: .seconds(2))
        copied = false
    }

    /// "0.1.0 (staging)", or "0.1.0" for a build with no label.
    static var version: String {
        let v = info("CFBundleShortVersionString") ?? ""
        guard let label = info("HFBuildLabel"), !label.isEmpty else { return v }
        return "\(v) (\(label))"
    }

    /// The address this device keeps up to date through, or before a household the one it would start at; its host
    /// only.
    private var addressHost: String {
        guard let text = store.status?.mailbox ?? LaunchOptions.current.mailbox else { return "None" }
        return URL(string: text)?.host ?? text
    }

    private static func info(_ key: String) -> String? {
        (Bundle.main.object(forInfoDictionaryKey: key) as? String).flatMap { $0.isEmpty ? nil : $0 }
    }
}

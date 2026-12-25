import UIKit
import UniformTypeIdentifiers

// Share → Homefellow (docs/app.md, "Share handoff"): photos from Photos or Files, or a CSV file, copied as they are
// into a folder of their own in the app group's inbox. The note then says to open Homefellow, and the app takes the
// inbox as it comes to the front and does the rest (the address book's import preview, or Save to Photos with a
// collection chosen), so nothing is saved to the household from here, and no keys or Rust are in the extension. The
// extension never opens the app itself: a share extension has no supported way to.

final class ShareViewController: UIViewController {
    /// The same app group and inbox the app reads (apps/ios/Core/ShareInbox.swift): `group.` and the app's bundle
    /// identifier, which is this extension's without `.ShareExtension`.
    private static let appGroup: String = {
        let id = Bundle.main.bundleIdentifier ?? ""
        let app = id.hasSuffix(".ShareExtension") ? String(id.dropLast(".ShareExtension".count)) : id
        return "group." + (app.hasPrefix("org.homefellow.app") ? app : "org.homefellow.app")
    }()
    private static let inboxFolder = "ShareInbox"
    /// The most files one share hands over.
    private static let maxFiles = 30

    private let line = UILabel()
    private var started = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = UIColor.systemBackground
        line.text = "Saving to Homefellow…"
        line.font = UIFont.preferredFont(forTextStyle: .headline)
        line.adjustsFontForContentSizeCategory = true
        line.textAlignment = .center
        line.numberOfLines = 0
        line.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(line)
        NSLayoutConstraint.activate([
            line.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            line.leadingAnchor.constraint(equalTo: view.layoutMarginsGuide.leadingAnchor),
            line.trailingAnchor.constraint(equalTo: view.layoutMarginsGuide.trailingAnchor),
        ])
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard !started else { return }
        started = true
        Task { await handOver() }
    }

    // MARK: Handing over

    @MainActor
    private func handOver() async {
        guard let share = Self.newShareFolder() else {
            finish(saying: "Homefellow couldn't take this. Open Homefellow and try again from there.", after: 2.5)
            return
        }
        let providers = (extensionContext?.inputItems as? [NSExtensionItem] ?? []).flatMap { $0.attachments ?? [] }
        var copied = 0
        for provider in providers.prefix(Self.maxFiles) {
            if await Self.copy(provider, into: share, index: copied) { copied += 1 }
        }
        guard copied > 0 else {
            try? FileManager.default.removeItem(at: share)
            finish(saying: "Homefellow takes photos and CSV files.", after: 2)
            return
        }
        finish(saying: "Saved for Homefellow. Open Homefellow to finish.", after: 2.5)
    }

    private func finish(saying words: String, after seconds: Double) {
        line.text = words
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            self?.extensionContext?.completeRequest(returningItems: nil, completionHandler: nil)
        }
    }

    /// A new folder in the inbox for this share, named so shares sort oldest first.
    private static func newShareFolder() -> URL? {
        guard let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroup) else { return nil }
        let stamp = String(format: "%013.0f", Date().timeIntervalSince1970 * 1000)
        let folder = container.appendingPathComponent(inboxFolder, isDirectory: true)
            .appendingPathComponent("\(stamp)-\(UUID().uuidString.prefix(8))", isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            return folder
        } catch {
            return nil
        }
    }

    /// The type a shared item is taken as: a CSV (or tab-separated) file, else a photo; nil for anything else.
    private static func wanted(_ provider: NSItemProvider) -> (type: UTType, ext: String)? {
        for (type, ext) in [(UTType.commaSeparatedText, "csv"), (UTType.tabSeparatedText, "tsv")] where provider.hasItemConformingToTypeIdentifier(type.identifier) {
            return (type, ext)
        }
        if provider.hasItemConformingToTypeIdentifier(UTType.image.identifier) {
            // The photo as it is (HEIC, JPEG, PNG…): its own kind names the file.
            let own = provider.registeredTypeIdentifiers.compactMap { UTType($0) }.first { $0.conforms(to: .image) }
            return (own ?? .image, own?.preferredFilenameExtension ?? "jpg")
        }
        return nil
    }

    /// Copies one shared item into the share's folder, as the file it is; false when it isn't one Homefellow takes
    /// or couldn't be read.
    private static func copy(_ provider: NSItemProvider, into folder: URL, index: Int) async -> Bool {
        guard let w = wanted(provider) else { return false }
        let type = w.type, ext = w.ext
        let base = (provider.suggestedName ?? "shared").replacingOccurrences(of: "/", with: "-")
        let named = base.lowercased().hasSuffix(".\(ext)") ? base : "\(base).\(ext)"
        let to = folder.appendingPathComponent(String(format: "%02d-", index) + named)
        return await withCheckedContinuation { done in
            _ = provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { url, _ in
                // The file is only there until this returns: copied now.
                guard let url else {
                    done.resume(returning: false)
                    return
                }
                do {
                    try FileManager.default.copyItem(at: url, to: to)
                    done.resume(returning: true)
                } catch {
                    done.resume(returning: false)
                }
            }
        }
    }
}

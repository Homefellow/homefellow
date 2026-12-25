import AppKit
import SwiftUI
import UniformTypeIdentifiers

// The Mac Photos sheets: making or editing a collection (its title, what it's for, the year and a note), and
// exporting a holiday card kit: the winning photos (the most liked chosen to begin with), a greeting, and the year's
// card list from the Address book in a printing service's columns, saved in a folder of its own where it's asked.

// MARK: Make or edit a collection

struct MacPhotoCollectionEditorSheet: View {
    let store: HomeStore
    /// The collection to edit; nil makes one.
    let editing: PhotoCollection?
    var kind: PhotoCollectionKind = .collection
    let onSaved: (RowID) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var draft = PhotoCollectionDraft()
    @State private var delivery: PhotoDelivery?
    @State private var busy = false
    @State private var failure: String?

    init(store: HomeStore, editing: PhotoCollection?, kind: PhotoCollectionKind = .collection, onSaved: @escaping (RowID) -> Void) {
        self.store = store
        self.editing = editing
        self.kind = kind
        self.onSaved = onSaved
    }

    /// The years offered: none, last year, this year and next, and the collection's own.
    private var years: [String] {
        var ys = PhotosWords.years(around: store.today)
        if let y = editing?.year, !ys.contains(y) { ys.insert(y, at: 0) }
        return ys
    }

    var body: some View {
        // Titled with the collection's own name while it's edited, never just "Edit".
        MacModalSheet(editing.map { $0.title.isEmpty ? "Edit" : $0.title } ?? PhotosWords.newCollection, width: 480, margins: false,
                      close: { dismiss() }) {
            Form {
                Section {
                    MacRowField("Title", text: $draft.title, prompt: "\(String(store.today.year)) holiday cards")
                }
                // What it's for: all three, each with its line, as the iPhone shows them; a click chooses one.
                Section("For") {
                    ForEach(PhotoCollectionKind.allCases) { k in
                        MacChoiceRow(words: PhotosWords.kind(k), line: PhotosWords.kindDetail(k), on: draft.kind == k) { draft.kind = k }
                    }
                }
                Section {
                    Picker("Year", selection: $draft.year) {
                        Text("None").tag("")
                        ForEach(years, id: \.self) { y in
                            Text(y).tag(y)
                        }
                    }
                }
                Section("Note") {
                    TextField("Note", text: $draft.note, prompt: Text("Pick by December 1").foregroundStyle(MacPalette.ink3), axis: .vertical)
                        .lineLimit(2...5)
                        .labelsHidden()
                        .foregroundStyle(MacPalette.ink)
                }
            }
            .macSheetForm(scrolls: false)
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                (busy ? "Saving\u{2026}" : (editing == nil ? "Make" : "Save"), !(busy || !draft.hasTitle), { Task { await save() } })
            }
        }
        .onAppear(perform: fill)
        .onChange(of: draft.kind) { _, k in
            // A holiday card is for a year: this one, unless one was chosen.
            if k == .holidayCard, draft.year.isEmpty { draft.year = String(store.today.year) }
        }
    }

    private func fill() {
        guard delivery == nil else { return }
        delivery = PhotoDelivery(editing, access: store.accessGeneration)
        if let editing {
            draft = PhotoCollectionDraft(editing)
        } else {
            draft = PhotoCollectionDraft(kind: kind, year: kind == .holidayCard ? String(store.today.year) : "")
        }
    }

    private func save() async {
        busy = true
        defer { busy = false }
        do {
            guard let request = try delivery?.request(draft, access: store.accessGeneration) else { return }
            let id = try await request.save(in: store)
            onSaved(id)
            dismiss()
        } catch {
            failure = PhotosWords.saveFailed(error)
        }
    }
}

// MARK: Export a holiday card kit

struct MacHolidayCardKitSheet: View {
    let store: HomeStore
    let page: PhotoCollectionPage
    /// After the kit is saved: the note to show ("Saved 4 photos and 18 households").
    let onSaved: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var chosen: Set<RowID> = []
    @State private var greeting = ""
    @State private var addList = true
    @State private var format: ExportFormat = .shutterfly
    @State private var onlyComplete = true
    @State private var households: Int?
    @State private var busy = false
    @State private var failure: String?
    /// The home library's print-size originals for the chosen picks, fetched as the choice changes while the sheet is
    /// open (as the iPhone's), and how many of the chosen came that way.
    @State private var prints = CardKitPrints()
    @State private var printCount = 0

    private var year: String { PhotosWords.cardYear(page.collection, today: store.today) }
    /// The photos that can go in a kit: those with a proof, in the collection's order (the most liked first).
    private var choices: [PhotoPick] { page.picksWithProof }
    private var listKey: String { "\(addList)|\(format.rawValue)|\(onlyComplete)" }
    private var chosenKey: String { chosen.sorted().joined(separator: ",") }

    /// Under its name: "4 photos · 18 households", and how many come at print size.
    private var summary: String {
        let line = MacCardKitWords.line(photos: chosen.count, households: store.showsContacts && addList ? households : nil)
        return printCount > 0 && !chosen.isEmpty ? "\(line) \u{00B7} \(PhotosWords.printSize(printCount))" : line
    }

    var body: some View {
        MacModalSheet(PhotosWords.exportKit, subtitle: summary, width: 600, scroll: .fits(MacSheetMetrics.editorScroll), margins: false,
                      spacing: MacSpace.s, close: { dismiss() }) {
            MacModalHeading(PhotosWords.winningPhotos)
                .macSheetMargin()
            MacSheetScroll {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 96, maximum: 130), spacing: MacSpace.s)], spacing: MacSpace.s) {
                    ForEach(choices) { pick in
                        let on = chosen.contains(pick.id)
                        Button {
                            if on { chosen.remove(pick.id) } else { chosen.insert(pick.id) }
                        } label: {
                            Color.clear
                                .aspectRatio(1, contentMode: .fit)
                                .overlay { MacPhotoThumbnail(store: store, file: pick.file, pixels: 260) }
                                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                                .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous)
                                    .strokeBorder(on ? MacPalette.ink : MacPalette.hairline, lineWidth: on ? 3 : 1))
                                .overlay(alignment: .topTrailing) {
                                    Image(systemName: on ? "checkmark.circle.fill" : "circle")
                                        .font(.mac(.lead))
                                        .foregroundStyle(MacPalette.cream)
                                        .shadow(radius: 2)
                                        .padding(MacSpace.xxs)
                                }
                                .overlay(alignment: .bottomLeading) {
                                    // On a small dark capsule, so it reads on any photo.
                                    if pick.votes > 0 {
                                        Label("\(pick.votes)", systemImage: "star.fill")
                                            .macText(.small)
                                            .foregroundStyle(MacPalette.cream)
                                            .labelStyle(MacTightLabel())
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 2)
                                            .background(Capsule().fill(MacPalette.fixedInk.opacity(0.72)))
                                            .padding(MacSpace.xxs)
                                    }
                                }
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.macTileHover(.rounded(8)))
                        .help(pick.caption ?? "")
                        .accessibilityLabel(pick.caption ?? "Photo")
                        .accessibilityAddTraits(on ? .isSelected : [])
                    }
                }
            }
            .frame(maxHeight: 230)
            .fixedSize(horizontal: false, vertical: true)
            .macSheetMargin()

            Form {
                Section {
                    MacRowField(PhotosWords.greeting, text: $greeting, prompt: PhotosWords.greetingExample, lines: 1...4)
                }
                if store.showsContacts {
                    Section(MacCardKitWords.cardListHeading(year)) {
                        Toggle(PhotosWords.includeCardList, isOn: $addList)
                        if addList {
                            Picker(PhotosWords.addressesFor, selection: $format) {
                                ForEach(ExportFormat.allCases) { f in
                                    Text(ContactsWords.format(f)).tag(f)
                                }
                            }
                            Toggle(PhotosWords.onlyComplete, isOn: $onlyComplete)
                        }
                    }
                }
            }
            .macSheetForm(scrolls: false)
        } foot: {
            MacSheetFoot(failure: failure, cancel: { dismiss() }) {
                (busy ? "Saving\u{2026}" : "Save\u{2026}", !(busy || chosen.isEmpty), { Task { await export() } })
            }
        }
        .onAppear { chosen = Set(HolidayCardKit.defaultWinners(page.picks)) }
        .task(id: listKey) { await countList() }
        .task(id: chosenKey) { await fetchPrints() }
        .onDisappear { prints.clear() }
    }

    /// Fetches the chosen picks' print-size originals from the home library (each once), so the sheet can say "2 at
    /// print size from the home library" before saving.
    private func fetchPrints() async {
        try? await Task.sleep(for: .milliseconds(300))
        guard !Task.isCancelled, !chosen.isEmpty else {
            printCount = 0
            return
        }
        _ = await prints.winners(choices.filter { chosen.contains($0.id) }, store: store)
        guard !Task.isCancelled else { return }
        printCount = prints.printCount
    }

    /// How many households the card list would have, as chosen.
    private func countList() async {
        guard store.showsContacts, addList else {
            households = nil
            return
        }
        let request = CsvExport(format: format, year: year, onlyComplete: onlyComplete)
        households = (try? await store.read { try await $0.exportContactsCSV(request) })?.rows
    }

    private func export() async {
        busy = true
        defer { busy = false }
        failure = nil
        // The chosen photos on this Mac, in the collection's order: a pick from the home library at print size when
        // the home hub answers, otherwise its proof.
        let winners = await prints.winners(choices.filter { chosen.contains($0.id) }, store: store)
        printCount = prints.printCount
        guard !winners.isEmpty else {
            failure = "Those photos haven't come to this Mac yet. Try again in a moment."
            return
        }
        var recipients: CsvExported?
        if store.showsContacts, addList {
            let request = CsvExport(format: format, year: year, onlyComplete: onlyComplete)
            do {
                recipients = try await store.read { try await $0.exportContactsCSV(request) }
            } catch {
                failure = (error as? CoreRefusal)?.words(for: .other) ?? "The card list couldn't be read. Try again."
                return
            }
        }
        let kit = HolidayCardKit.plan(year: year, winners: winners, recipients: recipients, greeting: greeting)
        let atPrintSize = printCount
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false
        panel.prompt = "Save here"
        panel.message = "The card kit goes in a folder of its own here."
        panel.begin { response in
            guard response == .OK, let parent = panel.url else { return }
            Task { @MainActor in
                do {
                    let folder = try await Task.detached(priority: .userInitiated) { try kit.write(into: parent) }.value
                    NSWorkspace.shared.activateFileViewerSelecting([folder])
                    onSaved(MacCardKitWords.saved(photos: kit.photoCount, households: kit.households, atPrintSize: atPrintSize))
                    dismiss()
                } catch {
                    failure = PhotosWords.kitFailed
                }
            }
        }
    }
}

/// The card kit sheet's lines, in the iPhone's words.
enum MacCardKitWords {
    /// Under the title: "4 photos · 18 households", or "Choose a photo or two." with none chosen.
    static func line(photos: Int, households: Int?) -> String {
        photos == 0 ? "Choose a photo or two." : PhotosWords.kit(photos: photos, households: households)
    }

    /// Over the card list's choices: "The 2026 card list".
    static func cardListHeading(_ year: String) -> String { "The \(year) card list" }

    /// The note once it's saved: "Saved 4 photos and 18 households", and "2 at print size from the home library"
    /// after it when some came as originals.
    static func saved(photos: Int, households: Int?, atPrintSize: Int) -> String {
        let base = PhotosWords.kitSaved(photos: photos, households: households)
        return atPrintSize > 0 ? "\(base). \(PhotosWords.printSize(atPrintSize))." : base
    }
}

import SwiftUI

// Export card kit, from a holiday card collection: the winning photos (the most liked chosen to begin with, tapped to
// choose others), a greeting, and the year's card list from the address book for Shutterfly, Minted, Avery labels or
// with every column, only complete addresses if asked. The kit is made as the choices change (`01-at-the-lake.jpg`,
// `recipients-shutterfly-2026.csv`, `card-notes.txt`) and shared from here: to Files, AirDrop or a printing service's
// app.

struct HolidayCardKitSheet: View {
    let page: PhotoCollectionPage

    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: Set<RowID> = []
    @State private var started = false
    @State private var greeting = ""
    @State private var addList = true
    @State private var format: ExportFormat = .shutterfly
    @State private var onlyComplete = true
    @State private var kit: HolidayCardKit?
    @State private var files: [URL] = []
    @State private var failure: String?
    /// The home library's print-size originals for its picks, fetched once while the sheet is open.
    @State private var prints = CardKitPrints()
    @State private var printCount = 0

    private var year: String { PhotosWords.cardYear(page.collection, today: store.today) }
    /// The photos that can go in a kit: those with a proof, in the collection's order (the most liked first).
    private var choices: [PhotoPick] { page.picksWithProof }
    private var key: String {
        "\(chosen.sorted().joined(separator: ","))|\(greeting)|\(addList)|\(format.rawValue)|\(onlyComplete)"
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 88, maximum: 140), spacing: Space.xs)], spacing: Space.xs) {
                        ForEach(choices) { pick in
                            choice(pick)
                        }
                    }
                    .padding(.vertical, Space.xxs)
                } header: {
                    HomeGroupHeading(text: PhotosWords.winningPhotos)
                }
                .listRowBackground(Palette.row)

                Section {
                    TextField(PhotosWords.greetingExample, text: $greeting, prompt: FieldPrompt.of(PhotosWords.greetingExample), axis: .vertical)
                        .lineLimit(1...4)
                        .font(.hf(.item))
                } header: {
                    HomeGroupHeading(text: PhotosWords.greeting)
                }
                .listRowBackground(Palette.row)

                if store.showsContacts {
                    Section {
                        Toggle(isOn: $addList.animation()) {
                            Text(PhotosWords.includeCardList).hfText(.item).foregroundStyle(Palette.ink)
                        }
                        .tint(Palette.ink)
                        if addList {
                            Picker(selection: $format) {
                                ForEach(ExportFormat.allCases) { f in
                                    Text(ContactsWords.format(f)).tag(f)
                                }
                            } label: {
                                Text(PhotosWords.addressesFor).foregroundStyle(Palette.ink)
                            }
                            .font(.hf(.item))
                            Toggle(isOn: $onlyComplete) {
                                Text(PhotosWords.onlyComplete).hfText(.item).foregroundStyle(Palette.ink)
                            }
                            .tint(Palette.ink)
                        }
                    } header: {
                        HomeGroupHeading(text: "The \(year) card list")
                    }
                    .listRowBackground(Palette.row)
                }

                Section {
                    if let kit {
                        Text(PhotosWords.kit(photos: kit.photoCount, households: kit.households)).hfText(.body).foregroundStyle(Palette.ink2)
                        if printCount > 0 {
                            Text(PhotosWords.printSize(printCount)).hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    if !files.isEmpty {
                        ShareLink(items: files) {
                            Label("Share card kit", systemImage: "square.and.arrow.up")
                                .hfText(.item)
                                .foregroundStyle(Palette.ink)
                                .frame(minHeight: Space.tapTarget)
                        }
                    } else if chosen.isEmpty {
                        Text("Choose a photo or two.").hfText(.body).foregroundStyle(Palette.ink2)
                    }
                }
                .listRowBackground(Palette.row)

                if let failure {
                    Section { FailedLine(text: failure) }
                        .listRowBackground(Color.clear)
                }
            }
            .personalForm()
            .navigationTitle(PhotosWords.exportKit)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Done") { dismiss() } }
            }
            .onAppear {
                guard !started else { return }
                started = true
                chosen = Set(HolidayCardKit.defaultWinners(page.picks))
            }
            .task(id: key) { await make() }
            .onDisappear {
                clearFiles()
                prints.clear()
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
    }

    private func choice(_ pick: PhotoPick) -> some View {
        let on = chosen.contains(pick.id)
        return Button {
            Haptics.selection()
            if on { chosen.remove(pick.id) } else { chosen.insert(pick.id) }
        } label: {
            Color.clear
                .aspectRatio(1, contentMode: .fit)
                .overlay { PhotoThumbnailView(file: pick.file, side: 140) }
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(on ? Palette.ink : Palette.hairline, lineWidth: on ? 3 : 1))
                .overlay(alignment: .topTrailing) {
                    Image(systemName: on ? "checkmark.circle.fill" : "circle")
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(on ? Palette.ink : Palette.cream)
                        .background(Circle().fill(on ? Palette.cream : Color.black.opacity(0.2)))
                        .padding(Space.xxs)
                }
                .overlay(alignment: .bottomLeading) {
                    if pick.votes > 0 {
                        Label("\(pick.votes)", systemImage: "star.fill")
                            .font(.onest(12, .semibold, follows: .caption))
                            .foregroundStyle(Palette.cream)
                            .shadow(radius: 2)
                            .padding(Space.xxs)
                    }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(pick.caption ?? "Photo")
        .accessibilityValue(PhotosWords.likes(pick.votes))
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// Makes the kit in a temporary folder of its own, as chosen, for sharing; typing waits a moment first.
    private func make() async {
        try? await Task.sleep(for: .milliseconds(300))
        guard !Task.isCancelled else { return }
        guard !chosen.isEmpty else {
            clearFiles()
            kit = nil
            return
        }
        // A pick from the home library comes at print size when the home hub answers; otherwise its proof.
        let winners = await prints.winners(choices.filter { chosen.contains($0.id) }, store: store)
        var recipients: CsvExported?
        if store.showsContacts, addList {
            let request = CsvExport(format: format, year: year, onlyComplete: onlyComplete)
            recipients = try? await store.read { try await $0.exportContactsCSV(request) }
        }
        guard !Task.isCancelled else { return }
        guard !winners.isEmpty else {
            clearFiles()
            kit = nil
            failure = "Those photos haven't come to this \(PlatformDevice.phoneWord) yet. Try again in a moment."
            return
        }
        let planned = HolidayCardKit.plan(year: year, winners: winners, recipients: recipients, greeting: greeting)
        do {
            let written = try await Task.detached(priority: .userInitiated) { try planned.writeTemporary() }.value
            guard !Task.isCancelled else {
                if let folder = written.first?.deletingLastPathComponent() { try? FileManager.default.removeItem(at: folder.deletingLastPathComponent()) }
                return
            }
            clearFiles()
            kit = planned
            files = written
            printCount = prints.printCount
            failure = nil
        } catch {
            failure = "That card kit couldn't be made. Try again."
        }
    }

    /// Removes the kit's temporary folder.
    private func clearFiles() {
        if let folder = files.first?.deletingLastPathComponent() {
            try? FileManager.default.removeItem(at: folder.deletingLastPathComponent())
        }
        files = []
    }
}

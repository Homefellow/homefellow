import SwiftUI

// docs/app.md section 17, "Who looks after what". From Biscuit's page: "Who looks after Biscuit?", a search field,
// the companies and people already in Who helps, and Add a new provider; a tap chooses, then "Provider role" with the
// provider's own line of work chosen to start, and a tap adds it. Paws & Claws can be chosen twice, once as vet
// and once as groomer. From a provider's page: the people, animals and things, The whole household first, then
// "Provider role".

struct HomeLooksAfterSheet: View {
    let page: EntityPage

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var query = ""
    @State private var chosen: Chosen?
    @State private var addingNew = false
    @State private var failure: String?
    @State private var job: String?
    @State private var once = HomeOnce()
    /// From a provider's page: the ones ticked, several at once ("household" for the whole household).
    @State private var ticked: [String] = []

    /// Who was picked: a provider (from someone's page), or someone or something (nil: the whole household).
    struct Chosen: Hashable {
        /// Who: one provider; from a provider's page, one or several (nil: the whole household).
        let others: [RowID?]
        let name: String
        /// The provider's own line of work, chosen to start.
        let does: String?
    }

    @State private var showAll = false
    private var policy: (items: [EntitySummary], household: Bool)? {
        showAll ? nil : PageLinks.policyTargets(page, lists: store.lists)
    }
    private var fromProvider: Bool { page.entityType == .provider }

    var body: some View {
        NavigationStack {
            Group {
                if let chosen {
                    whatFor(chosen)
                } else {
                    picker
                }
            }
            .personalForm()
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .sheet(isPresented: $addingNew) {
            AddToHomeSheet(adding: .someoneWhoHelps, initialName: query) { id, name, does in
                chosen = Chosen(others: [id], name: name, does: does)
            }
        }
    }

    // MARK: Who

    private var candidates: [EntitySummary] {
        let all = fromProvider ? (policy?.items ?? (store.lists.people + store.lists.animals + store.lists.vehicles + store.lists.appliances)) : PageLinks.providers(store.lists.providers, for: page.entityType)
        return all.filter { $0.id != page.id && PageLinks.matches($0, query: query) }
    }

    private var picker: some View {
        List {
            Section {
                if fromProvider, query.isEmpty, policy?.household != false {
                    Button { tick("household") } label: {
                        HStack(spacing: Space.s) {
                            HouseholdPicture(size: PictureSize.picker.side(at: typeSize))
                            Text("The whole household").hfText(.item).foregroundStyle(Palette.ink)
                            Spacer(minLength: 0)
                            tickMark("household")
                        }
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                    .accessibilityAddTraits(ticked.contains("household") ? .isSelected : [])
                    .listRowBackground(Palette.row)
                }
                ForEach(candidates) { e in
                    Button {
                        Haptics.selection()
                        if fromProvider {
                            tick(e.id)
                        } else {
                            chosen = Chosen(others: [e.id], name: e.linkName, does: e.kind)
                        }
                    } label: {
                        HStack(spacing: Space.s) {
                            PictureView(picture: e.picture, name: e.name, id: e.id, size: .picker)
                                .accessibilityHidden(true)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(e.name).hfText(.item).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
                                if let k = HomeWords.recordLine(e) { Text(k).hfText(.body).foregroundStyle(Palette.ink2) }
                            }
                            Spacer(minLength: 0)
                            if fromProvider { tickMark(e.id) }
                        }
                        .frame(minHeight: Space.tapTarget)
                        .contentShape(Rectangle())
                    }
                    .accessibilityAddTraits(ticked.contains(e.id) ? .isSelected : [])
                    .listRowBackground(Palette.row)
                }
                if policy == nil, candidates.isEmpty, !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Text(fromProvider ? "No matching records." : "No matching providers.").hfText(.body).foregroundStyle(Palette.ink2)
                }
                if let policy {
                    if candidates.isEmpty && (!policy.household || !query.isEmpty) {
                        Text("No other matches for this coverage.").hfText(.body).foregroundStyle(Palette.ink2)
                    }
                    Button("Show all records") { showAll = true }.listRowBackground(Palette.row)
                }
                if !fromProvider {
                    Button { addingNew = true } label: { HomeAddRow(text: "Add a new provider") }
                        .listRowBackground(Palette.row)
                }
            }
        }
        .listStyle(.insetGrouped)
        .mainButtonBar {
            if fromProvider {
                // Several at once, as the provider's own trade ("Add as dentist"); "Provider role" to say otherwise.
                let does = HomeWords.text(page, "does")
                VStack(spacing: Space.xxs) {
                    if let failure { FailedLine(text: failure) }
                    if ticked.isEmpty {
                        Text(PageFacts.coverageLinks(page) ? "Choose who or what this policy covers." : "Choose people, pets or items to link.").hfText(.body).foregroundStyle(Palette.ink2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    if !ticked.isEmpty && !query.isEmpty {
                        Button("Clear search (\(ticked.count) selected)") { query = "" }.borderedCapsule()
                    }
                    Button(PageFacts.coverageLinks(page) ? "Save links" : HomeLooksAfter.addButton(does)) {
                        let c = chosenTicked(does: does)
                        if let does { Task { await once.run { await add(c, job: does) } } } else { chosen = c }
                    }
                    .buttonStyle(.main)
                    .disabled(ticked.isEmpty || once.busy)
                    if policy == nil, does != nil {
                        Button("Change role") { chosen = chosenTicked(does: does) }.borderedCapsule().disabled(ticked.isEmpty)
                    }
                }
            }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always))
        .navigationTitle(fromProvider ? (PageFacts.coverageLinks(page) ? "Who or what is covered?" : "Link people or items") : "Choose a provider")
    }

    private func tick(_ key: String) {
        Haptics.selection()
        ticked = PageLinks.toggle(key, in: ticked)
    }

    private func tickMark(_ key: String) -> some View {
        Image(systemName: ticked.contains(key) ? "checkmark.circle.fill" : "circle")
            .font(.title3)
            .foregroundStyle(ticked.contains(key) ? Palette.ink : Palette.ink3)
            .accessibilityHidden(true)
    }

    /// The ones ticked, as one choice.
    private func chosenTicked(does: String?) -> Chosen {
        let others: [RowID?] = ticked.map { $0 == "household" ? nil : $0 }
        let names = ticked.map { key in key == "household" ? "The whole household" : (store.entity(key)?.linkName ?? "") }
        return Chosen(others: others, name: HomeWords.list(names), does: does)
    }

    // MARK: What for

    private func whatFor(_ c: Chosen) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.m) {
                Text(c.name).hfText(.item).foregroundStyle(Palette.ink2)
                // The provider's own line of work is chosen to start; the main button adds what's chosen.
                HomeChoiceTaps(choices: HomeWords.helperTaps, chosen: $job, canClear: false)
                if let failure { FailedLine(text: failure) }
            }
            .sideMargins()
            .padding(.vertical, Space.m)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .mainButtonBar {
            VStack(spacing: Space.xxs) {
                if job == nil {
                    Text("Tap what they do.").hfText(.body).foregroundStyle(Palette.ink2).frame(maxWidth: .infinity, alignment: .leading)
                }
                Button(HomeLooksAfter.addButton(job)) { Task { await once.run { await add(c, job: job ?? "other") } } }
                    .buttonStyle(.main)
                    .disabled(job == nil || once.busy)
            }
        }
        .navigationTitle("Provider role")
        .onAppear { job = c.does.flatMap { d in HomeWords.helperTaps.contains { $0.id == d } ? d : nil } }
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button("Back", systemImage: "chevron.backward") { failure = nil; chosen = nil }
            }
        }
    }

    private func add(_ c: Chosen, job: String) async {
        do {
            let done: Done
            if fromProvider {
                done = try await store.change { [provider = page.id] in
                    try await $0.addUses(provider: provider, entities: c.others, job: job)
                }
            } else {
                guard let provider = c.others.first ?? nil else { return }
                done = try await store.change { [entity = page.id] in try await $0.addUse(entity: entity, provider: provider, job: job) }
            }
            Haptics.success()
            dismiss()
            router.show("Added", undo: done.entry.map { AddModel.undoing($0, store: store, router: router) })
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

import SwiftUI
import UIKit

// Adding or editing a household in the address book, every field on one screen like Contacts' edit: the name on the
// envelope (the one thing needed), the greeting, who's in it, who in Home it's for, the address, how to reach them,
// tags, when the address was checked (picked, never typed) and notes. ✕ cancels; ✓ saves only what changed.

struct ContactEditorSheet: View {
    /// The household to edit; nil adds one.
    let editing: Contact?
    /// Every tag the address book has, to tap.
    let knownTags: [String]
    let onSaved: (RowID) -> Void

    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var draft = ContactDraft()
    @State private var delivery: ContactDelivery?
    @State private var checked = false
    @State private var checkedOn = Date()
    @State private var newTag = ""
    @State private var saving = false
    @State private var failure: String?
    /// Every tag the address book has, read here when none were given (from a household's page).
    @State private var readTags: [String] = []
    @FocusState private var labelFocused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Name on the envelope", text: $draft.label, prompt: FieldPrompt.of("Name on the envelope"))
                        .font(.onest(22, follows: .title2))
                        .textInputAutocapitalization(.words)
                        .focused($labelFocused)
                    field("Greeting", $draft.greeting, prompt: "Alex & Priya")
                    field("Who's in it", $draft.members, prompt: "Alex, Priya, Leo, Maya")
                    Picker(selection: $draft.person) {
                        Text("No one").tag(RowID?.none)
                        ForEach(store.lists.people) { p in
                            Text(p.name).tag(RowID?.some(p.id))
                        }
                    } label: {
                        Text("In Home").foregroundStyle(Palette.ink)
                    }
                    .font(.hf(.item))
                }
                .listRowBackground(Palette.row)

                Section {
                    field("Street", $draft.street1, prompt: "12 Oak St")
                    field("Apartment or suite", $draft.street2)
                    field("City", $draft.city)
                    field("State or region", $draft.region)
                    field("ZIP or postal code", $draft.postalCode, keyboard: .numbersAndPunctuation)
                    field("Country", $draft.country)
                    Toggle(isOn: $checked.animation()) {
                        Text("Address checked").hfText(.item).foregroundStyle(Palette.ink)
                    }
                    .tint(Palette.ink)
                    if checked {
                        DatePicker("Checked on", selection: $checkedOn, displayedComponents: [.date])
                            .font(.hf(.item))
                    }
                } header: {
                    HomeGroupHeading(text: "Address")
                }
                .listRowBackground(Palette.row)

                Section {
                    field("Phone", $draft.phone, keyboard: .phonePad)
                    field("Email", $draft.email, keyboard: .emailAddress)
                } header: {
                    HomeGroupHeading(text: "How to reach them")
                }
                .listRowBackground(Palette.row)

                Section {
                    ContactTagChips(known: knownTags.isEmpty ? readTags : knownTags, chosen: $draft.tags)
                    HStack(spacing: Space.s) {
                        TextField("New tag", text: $newTag, prompt: FieldPrompt.of("New tag"))
                            .font(.hf(.item))
                            .submitLabel(.done)
                            .onSubmit(addTag)
                        Button("Add", action: addTag)
                            .borderedCapsule()
                            .disabled(ContactsWords.canonicalTag(newTag) == nil)
                    }
                } header: {
                    HomeGroupHeading(text: "Tags")
                }
                .listRowBackground(Palette.row)

                Section {
                    TextField("Notes", text: $draft.notes, prompt: FieldPrompt.of("Notes"), axis: .vertical)
                        .lineLimit(3...8)
                        .font(.hf(.body))
                } header: {
                    HomeGroupHeading(text: "Notes")
                }
                .listRowBackground(Palette.row)

                if let failure {
                    Section { FailedLine(text: failure) }
                        .listRowBackground(Color.clear)
                }
            }
            .personalForm()
            .navigationTitle(ContactsWords.editorTitle(adding: editing == nil))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { ToolbarCancelButton { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    ToolbarConfirmButton(fallbackTitle: editing == nil ? "Add" : "Save", accessibilityLabel: editing == nil ? "Add household" : "Save") {
                        Task { await save() }
                    }
                    .disabled(saving || !draft.hasLabel)
                }
            }
            .onAppear(perform: fill)
            .task {
                guard knownTags.isEmpty else { return }
                readTags = ContactsWords.allTags((try? await store.read { try await $0.contacts() }) ?? [])
            }
        }
        .presentationDragIndicator(.visible)
    }

    /// A field with its name on the left and the text on the right, as Contacts' edit has them.
    private func field(_ label: String, _ text: Binding<String>, prompt: String = "", keyboard: UIKeyboardType = .default) -> some View {
        LabeledContent {
            TextField(prompt, text: text, prompt: FieldPrompt.of(prompt))
                .multilineTextAlignment(.trailing)
                .keyboardType(keyboard)
                .textInputAutocapitalization(keyboard == .emailAddress ? TextInputAutocapitalization.never : TextInputAutocapitalization.words)
                .autocorrectionDisabled(keyboard == .emailAddress || keyboard == .phonePad)
        } label: {
            Text(label).foregroundStyle(Palette.ink)
        }
        .font(.hf(.item))
    }

    private func fill() {
        guard delivery == nil else { return }
        delivery = ContactDelivery(editing)
        guard let editing else {
            labelFocused = true
            return
        }
        draft = ContactDraft(editing)
        if let day = editing.verifiedDay {
            checked = true
            checkedOn = day.start(in: store.zone)
        }
    }

    private func addTag() {
        guard let t = ContactsWords.canonicalTag(newTag) else { return }
        if !draft.tags.contains(t) { draft.tags.append(t) }
        newTag = ""
    }

    private func save() async {
        guard !saving, delivery?.original?.id == editing?.id else { return }
        var d = draft
        d.verifiedOn = checked ? Day(checkedOn, in: store.zone) : nil
        guard let submission = delivery?.request(d) else { return }
        saving = true
        defer { saving = false }
        do {
            let id = try await submission.save(in: store)
            Haptics.success()
            onSaved(id)
            dismiss()
        } catch {
            failure = ContactsWords.saveFailed(error)
        }
    }
}

/// The tags to tap: every tag the address book has and those chosen, each a chip that's filled while chosen.
struct ContactTagChips: View {
    let known: [String]
    @Binding var chosen: [String]

    var body: some View {
        let all = Array(Set(known + chosen)).sorted()
        if all.isEmpty {
            Text("No tags yet").hfText(.body).foregroundStyle(Palette.ink2)
        } else {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 120), spacing: Space.xs)], alignment: .leading, spacing: Space.xs) {
                ForEach(all, id: \.self) { t in
                    ContactChip(title: ContactsWords.tag(t), on: chosen.contains(t)) {
                        if let i = chosen.firstIndex(of: t) { chosen.remove(at: i) } else { chosen.append(t) }
                    }
                }
            }
            .padding(.vertical, Space.xxs)
        }
    }
}

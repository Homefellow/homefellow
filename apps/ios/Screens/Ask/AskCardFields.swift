import SwiftUI

/// One review form, with the platform's own presentation and buttons.
struct AskProposalEditSheet: View {
    let confirmLabel: String
    @State var draft: AskCardDraft
    let onSave: (AskCardEdit) -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        #if os(macOS)
        VStack(alignment: .leading, spacing: MacSpace.m) {
            Text("Edit change").macText(.heading).foregroundStyle(MacPalette.ink)
            fields.formStyle(.grouped)
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.buttonStyle(.macPush).keyboardShortcut(.cancelAction)
                confirm.buttonStyle(.macPrimary).keyboardShortcut(.defaultAction)
            }
        }
        .padding(MacSpace.l)
        .frame(width: 440)
        #else
        NavigationStack {
            fields
                .navigationTitle("Edit change")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Cancel") { dismiss() }
                    }
                    ToolbarItem(placement: .confirmationAction) { confirm }
                }
        }
        #endif
    }

    private var fields: some View {
        Form {
            ForEach(draft.fields) { field in
                let text = Binding(get: { draft[field] }, set: { draft[field] = $0 })
                TextField(
                    field.prompt, text: text,
                    axis: field.kind == .items || field.kind == .multiline ? .vertical : .horizontal
                )
                .accessibilityLabel(field.label)
            }
        }
    }

    private var confirm: some View {
        // The number of items in the original button may no longer apply.
        Button(draft.fields.contains { $0.kind == .items } ? "Confirm" : confirmLabel) {
            if let edit = draft.edit { onSave(edit) }
        }
        .disabled(draft.edit == nil)
    }
}

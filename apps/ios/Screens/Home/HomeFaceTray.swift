import SwiftUI
import UIKit

/// "A picture for Biscuit": the tray as a sheet, from a page's picture.
struct HomePictureSheet: View {
    @State var draft: PortraitDraft
    @Environment(Router.self) private var router
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var failure: String?
    @State private var saving = false

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    Group {
                        if let photo = draft.photo {
                            Image(uiImage: photo).resizable().scaledToFill()
                                .frame(width: PictureSize.page.side(at: typeSize), height: PictureSize.page.side(at: typeSize)).clipShape(Circle())
                        } else {
                            PictureView(picture: draft.shown, name: draft.name, id: draft.entity, size: .page)
                        }
                    }
                    .frame(maxWidth: .infinity)
                    .animation(Motion.or(Motion.facePaints, reduce: reduceMotion), value: draft.shown)
                    FaceTray(name: draft.name, id: draft.entity, type: draft.type, kind: draft.kind,
                             current: draft.shown, pendingPhoto: draft.photo, isSelf: draft.entity == store.me) {
                        draft.choice = $0
                    }
                    if let failure { FailedLine(text: failure).sideMargins() }
                }
                .padding(.top, Space.m)
            }
            .sheetBackground()
            .navigationTitle("A picture for \(draft.name)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }.disabled(!draft.changed || saving)
                }
            }
        }
        // At the largest sizes the picture and two rows of faces don't fit half the screen: the sheet opens tall.
        .presentationDetents(typeSize.isAccessibilitySize ? [.large] : [.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func save() async {
        guard !saving, draft.changed else { return }
        saving = true
        defer { saving = false }
        do {
            let receipt = try await store.savePortrait(draft)
            if let entry = receipt.entry {
                router.show("Picture changed", undo: AddModel.undoing(entry, store: store, router: router))
                Haptics.success()
            }
            dismiss()
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

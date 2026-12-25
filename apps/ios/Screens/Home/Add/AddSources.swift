import Contacts
import ContactsUI
import SwiftUI

/// The system's contact picker, shown while `isPresented`. No permission is asked: Homefellow sees only the one
/// contact chosen.
struct ContactPicker: UIViewControllerRepresentable {
    @Binding var isPresented: Bool
    let picked: (FoundHelper) -> Void

    func makeUIViewController(context: Context) -> UIViewController { UIViewController() }

    func updateUIViewController(_ host: UIViewController, context: Context) {
        context.coordinator.parent = self
        guard isPresented, !context.coordinator.showing else { return }
        context.coordinator.showing = true
        let picker = CNContactPickerViewController()
        picker.delegate = context.coordinator
        // From whatever is on top (the adding sheet is itself presented), a turn later so it's in the window.
        DispatchQueue.main.async {
            var top = host.view.window?.rootViewController
            while let next = top?.presentedViewController, !next.isBeingDismissed { top = next }
            guard let top else { context.coordinator.showing = false; isPresented = false; return }
            top.present(picker, animated: true)
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(parent: self) }

    final class Coordinator: NSObject, CNContactPickerDelegate {
        var parent: ContactPicker
        var showing = false
        init(parent: ContactPicker) { self.parent = parent }

        func contactPicker(_ picker: CNContactPickerViewController, didSelect contact: CNContact) {
            showing = false
            parent.isPresented = false
            parent.picked(ContactReading.helper(contact))
        }

        func contactPickerDidCancel(_ picker: CNContactPickerViewController) {
            showing = false
            parent.isPresented = false
        }
    }
}

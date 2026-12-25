import Foundation
import SwiftUI
import VisionKit

/// "Scan the VIN": the phone's own live scanner over the windshield or the door frame, and the VIN it finds with
/// the maker and year it gives. Where the camera can't scan (a simulator, no camera allowed), the VIN can be typed.
struct VINScanSheet: View {
    let use: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var found: String?
    @State private var typed = ""

    private var canScan: Bool { DataScannerViewController.isSupported && DataScannerViewController.isAvailable }
    private var thisYear: Int { Calendar.current.component(.year, from: .now) }

    var body: some View {
        NavigationStack {
            VStack(spacing: Space.m) {
                if canScan {
                    VINScanner(found: $found)
                        .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
                        .overlay(alignment: .top) {
                            Text("Point at the VIN on the windshield or door frame")
                                .hfText(.body).foregroundStyle(.white)
                                .padding(.horizontal, Space.s).padding(.vertical, Space.xs)
                                .background(Capsule().fill(.black.opacity(0.45)))
                                .padding(.top, Space.s)
                        }
                } else {
                    VStack(alignment: .leading, spacing: Space.s) {
                        Text("This \(PlatformDevice.word) can't scan here. Type the VIN instead: it's on the windshield, driver's side, or the door frame.")
                            .hfText(.body).foregroundStyle(Palette.ink2)
                        TextField("17 letters and numbers", text: $typed, prompt: FieldPrompt.of("17 letters and numbers"))
                            .font(.onest(20, .medium, follows: .title3))
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled()
                            .padding(Space.s)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Palette.row))
                            .onChange(of: typed) { _, t in found = VIN.normalized(t).flatMap { VIN.checks($0) ? $0 : nil } }
                        if !typed.isEmpty, found == nil, typed.filter({ $0.isLetter || $0.isNumber }).count >= 17 {
                            Text("That doesn't read as a VIN. Check each character.").hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                    Spacer()
                }
                if let vin = found {
                    VStack(alignment: .leading, spacing: Space.xxs) {
                        Text(VINWords.found(vin, thisYear: thisYear)).hfText(.lead).foregroundStyle(Palette.ink)
                        Text(vin).font(.system(.body, design: .monospaced)).foregroundStyle(Palette.ink2)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(Space.margin)
            .background(Palette.sheet.ignoresSafeArea())
            .navigationTitle("Scan the VIN")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { ToolbarCloseButton(fallbackTitle: "Cancel", accessibilityLabel: "Cancel") { dismiss() } } }
            .mainButtonBar(ground: Palette.sheet) {
                if let vin = found {
                    Button("Use this") { Haptics.success(); use(vin) }.buttonStyle(.main)
                }
            }
            .onChange(of: found) { _, f in if f != nil { Haptics.selection() } }
        }
    }
}

/// VisionKit's live scanner, looking for a VIN as a barcode or as text.
struct VINScanner: UIViewControllerRepresentable {
    @Binding var found: String?

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.code39, .code128, .dataMatrix, .qr]), .text()],
                                                qualityLevel: .accurate, isHighlightingEnabled: true)
        scanner.delegate = context.coordinator
        try? scanner.startScanning()
        return scanner
    }

    func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator(found: $found) }

    @MainActor
    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let found: Binding<String?>
        init(found: Binding<String?>) { self.found = found }

        func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
            for item in allItems {
                let text: String
                switch item {
                case .barcode(let b): text = b.payloadStringValue ?? ""
                case .text(let t): text = t.transcript
                @unknown default: continue
                }
                if let vin = VIN.found(in: text).first {
                    found.wrappedValue = vin
                    return
                }
            }
        }
    }
}

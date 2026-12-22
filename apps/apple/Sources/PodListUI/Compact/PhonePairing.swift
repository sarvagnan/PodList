#if os(iOS)
import PodListData
import SwiftUI
import VisionKit

/// Pairing input for the iPhone and iPad: a secure code field, the system Paste button for a copied
/// pairing link and, where the camera is available, a QR scanner. A link fills the server address too.
/// The code is never saved in a draft; `ApplicationModel` sends it once and forgets it.
struct PhonePairingFields: View {
    @Bindable var app: ApplicationModel
    /// Runs after a scanned or pasted link fills the fields, e.g. to connect or pair at once.
    let received: () -> Void
    @State private var scanning = false
    @State private var pasteIssue: String?

    var body: some View {
        SecureField("Pairing Code or Link", text: $app.pairingInput)
            .textInputAutocapitalization(.never).autocorrectionDisabled()
            .textContentType(.oneTimeCode)
            .accessibilityIdentifier("connect.pairing")
        HStack {
            PasteButton(payloadType: String.self) { values in
                guard let value = values.first(where: { ServerAccess.link($0) != nil }) else {
                    pasteIssue = "The copied text isn’t a PodList pairing link. Copy the link from Settings → Devices on your server."
                    return
                }
                pasteIssue = nil
                app.acceptAddress(value)
                received()
            }
            .labelStyle(.titleAndIcon)
            .accessibilityHint("Pastes a pairing link copied from your server")
            if PhonePairingScanner.supported {
                Spacer()
                Button("Scan QR Code", systemImage: "qrcode.viewfinder") { scanning = true }
                    .buttonStyle(.borderless)
            }
        }
        .disabled(app.connecting)
        .sheet(isPresented: $scanning) {
            NavigationStack {
                PhonePairingScanner { value in
                    scanning = false
                    pasteIssue = nil
                    app.acceptAddress(value)
                    received()
                }
                .ignoresSafeArea(edges: .bottom)
                .navigationTitle("Scan Pairing Code")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { scanning = false } } }
            }
        }
        if let pasteIssue { Text(pasteIssue).foregroundStyle(.red) }
    }
}

/// Reads one QR code that holds a PodList pairing link. Other codes are ignored.
struct PhonePairingScanner: View {
    let found: (String) -> Void

    /// The scanner needs a camera and the app's camera usage description.
    @MainActor static var supported: Bool {
        Bundle.main.object(forInfoDictionaryKey: "NSCameraUsageDescription") != nil && DataScannerViewController.isSupported
    }

    var body: some View {
        if DataScannerViewController.isAvailable {
            Scanner(found: found)
        } else {
            ContentUnavailableView("Camera Unavailable", systemImage: "camera",
                                   description: Text("Allow camera access for PodList in Settings, or paste the pairing link instead."))
        }
    }

    private struct Scanner: UIViewControllerRepresentable {
        let found: (String) -> Void

        func makeCoordinator() -> Coordinator { Coordinator(found: found) }

        func makeUIViewController(context: Context) -> DataScannerViewController {
            let scanner = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])],
                                                    qualityLevel: .balanced, recognizesMultipleItems: false,
                                                    isHighFrameRateTrackingEnabled: false, isHighlightingEnabled: true)
            scanner.delegate = context.coordinator
            return scanner
        }

        func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {
            context.coordinator.found = found
            if !scanner.isScanning { try? scanner.startScanning() }
        }

        static func dismantleUIViewController(_ scanner: DataScannerViewController, coordinator: Coordinator) {
            scanner.stopScanning()
        }

        @MainActor final class Coordinator: NSObject, DataScannerViewControllerDelegate {
            var found: (String) -> Void
            private var done = false
            init(found: @escaping (String) -> Void) { self.found = found }

            func dataScanner(_ dataScanner: DataScannerViewController, didAdd addedItems: [RecognizedItem],
                             allItems: [RecognizedItem]) {
                for item in addedItems {
                    guard !done, case .barcode(let code) = item, let value = code.payloadStringValue,
                          ServerAccess.link(value) != nil else { continue }
                    done = true
                    dataScanner.stopScanning()
                    found(value)
                }
            }
        }
    }
}
#endif

import AVFoundation
import SwiftUI
import UI
import VisionKit

/// The system's camera scanner, reading QR codes; it says so where the camera can't be used.
struct CodeScanner: View {
    @Binding var isOff: Bool
    let onFound: (String) -> Void
    @Environment(\.openURL) private var openURL
    @State private var access = AVAccess.unknown

    private enum AVAccess { case unknown, allowed, denied }

    var body: some View {
        Group {
            switch access {
            case .unknown: Color.clear
            case .allowed: ScannerScreen(onFound: onFound).viewfinder()
            case .denied:
                EmptyState(
                    String(localized: "Camera is off"), systemImage: "camera",
                    message: String(localized: "Allow it to scan the code."),
                    action: PageAction(String(localized: "Open Settings")) {
                        if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
                    })
            }
        }
        .task {
            let isAllowed = await AVCaptureDevice.requestAccess(for: .video)
            access = isAllowed && DataScannerViewController.isSupported ? .allowed : .denied
            isOff = access == .denied
        }
    }
}

private struct ScannerScreen: UIViewControllerRepresentable {
    let onFound: (String) -> Void

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])], isGuidanceEnabled: false,
            isHighlightingEnabled: true)
        scanner.delegate = context.coordinator
        try? scanner.startScanning()
        return scanner
    }

    func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {
        if !scanner.isScanning { try? scanner.startScanning() }
    }

    static func dismantleUIViewController(_ scanner: DataScannerViewController, coordinator: Coordinator) {
        scanner.stopScanning()
    }

    func makeCoordinator() -> Coordinator { Coordinator(onFound: onFound) }

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        private var onFound: ((String) -> Void)?

        init(onFound: @escaping (String) -> Void) { self.onFound = onFound }

        func dataScanner(
            _ scanner: DataScannerViewController, didAdd added: [RecognizedItem], allItems: [RecognizedItem]
        ) {
            for case .barcode(let code) in added {
                guard let link = code.payloadStringValue else { continue }
                // One code, once.
                onFound?(link)
                onFound = nil
                return
            }
        }
    }
}

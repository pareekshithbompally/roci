#if os(iOS)
    import SwiftUI
    import UI

    /// First open: what the app is, the one thing to do, and what works without a Mac.
    public struct PairingView<Scanner: View>: View {
        private let appName: String
        private let isPairing: Bool
        private let failure: String?
        private let scanner: (@escaping (String) -> Void, Binding<Bool>) -> Scanner
        private let onLink: (String) -> Void
        private let onDictate: () -> Void
        private let onSample: () -> Void
        @State private var isScanning = false

        /// `scanner`: the camera, which calls back with the link it read and says whether it is off; `onLink` pairs with it;
        /// `onDictate`: dictates on this iPhone; `onSample`: opens the app on made-up data.
        public init(
            appName: String, isPairing: Bool, failure: String?, onLink: @escaping (String) -> Void,
            onDictate: @escaping () -> Void, onSample: @escaping () -> Void,
            @ViewBuilder scanner: @escaping (@escaping (String) -> Void, Binding<Bool>) -> Scanner
        ) {
            self.appName = appName
            self.isPairing = isPairing
            self.failure = failure
            self.onLink = onLink
            self.onDictate = onDictate
            self.onSample = onSample
            self.scanner = scanner
        }

        public var body: some View {
            ScrollView {
                VStack(spacing: Spacing.xLarge) {
                    WelcomeHeader(PhoneCopy.headline(appName: appName), detail: PhoneCopy.connect(appName: appName))
                    start
                    if let failure, !isScanning { FailureNote(failure) }
                    links
                }
                .multilineTextAlignment(.center)
                .padding(Spacing.xLarge)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(.center, for: .alignment)
            .scrollBounceBehavior(.basedOnSize)
            .welcomeGround()
            .tint(Palette.accent)
            .bottomSheet(PhoneCopy.scan, isPresented: $isScanning) {
                PairingSheet(
                    appName: appName, isPairing: isPairing, failure: failure, onLink: onLink, scanner: scanner)
            }
        }

        private var start: some View {
            VStack(spacing: Spacing.medium) {
                button(isPairing ? PhoneCopy.pairing : PhoneCopy.getStarted) { isScanning = true }
                    .buttonStyle(.glassProminent)
                    .tint(Palette.glowCore)
                button(PhoneCopy.dictateHere, action: onDictate).buttonStyle(.glass)
                button(PhoneCopy.trySample, action: onSample).buttonStyle(.glass)
            }
            .controlSize(.extraLarge)
            .disabled(isPairing)
            // As wide as the longest, all three alike.
            .fixedSize(horizontal: true, vertical: false)
        }

        private func button(_ title: String, action: @escaping () -> Void) -> some View {
            Button(action: action) { Text(title).frame(maxWidth: .infinity) }
        }

        private var links: some View {
            HStack(spacing: Spacing.large) {
                if let url = AppLinks.privacy { Link(AppLinks.privacyTitle, destination: url) }
                if let url = AppLinks.support { Link(AppLinks.supportTitle, destination: url) }
            }
            .font(Typography.callout)
            .foregroundStyle(Palette.secondaryText)
        }
    }

    /// The camera, then how pairing goes, in one window; paired, the app itself takes the page's place.
    private struct PairingSheet<Scanner: View>: View {
        let appName: String
        let isPairing: Bool
        let failure: String?
        let onLink: (String) -> Void
        let scanner: (@escaping (String) -> Void, Binding<Bool>) -> Scanner
        /// The camera is on: until it reads a code, and again when asked.
        @State private var isReading = true
        @State private var isCameraOff = false

        var body: some View {
            ScrollView {
                VStack(spacing: Spacing.large) {
                    ScanWindow(isReading: isReading) { window }
                    if !isCameraOff {
                        Text(PhoneCopy.whereTheCodeIs(appName: appName))
                            .font(Typography.callout)
                            .foregroundStyle(Palette.secondaryText)
                            .multilineTextAlignment(.center)
                    }
                }
                .padding(Spacing.large)
            }
            .scrollBounceBehavior(.basedOnSize)
            // The Camera app may have read the code instead.
            .onChange(of: isPairing) { if isPairing { isReading = false } }
        }

        @ViewBuilder private var window: some View {
            if isReading {
                scanner(
                    { link in
                        isReading = false
                        onLink(link)
                    }, $isCameraOff)
            } else if let failure, !isPairing {
                VStack(spacing: Spacing.large) {
                    FailureNote(failure)
                    Button(PhoneCopy.scanAgain) { isReading = true }.buttonStyle(.pill)
                }
                .padding(Spacing.large)
            } else {
                VStack(spacing: Spacing.medium) {
                    AppMark(size: IconSize.xLarge)
                    ProgressView(PhoneCopy.pairing)
                }
            }
        }
    }

    #Preview("Welcome") {
        PairingView(
            appName: "App", isPairing: false, failure: nil, onLink: { _ in }, onDictate: {}, onSample: {},
            scanner: { _, _ in Rectangle() })
    }
#endif

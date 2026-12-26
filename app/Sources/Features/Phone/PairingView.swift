#if os(iOS)
    import SwiftUI
    import UI

    /// First open: what the app is, and the one thing to do.
    public struct PairingView<Scanner: View>: View {
        private let appName: String
        private let isPairing: Bool
        private let failure: String?
        private let scanner: (@escaping (String) -> Void) -> Scanner
        private let onLink: (String) -> Void
        @State private var isScanning = false

        /// `scanner`: the camera, which calls back with the link it read; `onLink` pairs with it.
        public init(
            appName: String, isPairing: Bool, failure: String?, onLink: @escaping (String) -> Void,
            @ViewBuilder scanner: @escaping (@escaping (String) -> Void) -> Scanner
        ) {
            self.appName = appName
            self.isPairing = isPairing
            self.failure = failure
            self.onLink = onLink
            self.scanner = scanner
        }

        public var body: some View {
            ScrollView {
                VStack(spacing: Spacing.xLarge) {
                    AppMark(size: IconSize.hero)
                    VStack(spacing: Spacing.medium) {
                        Text(PhoneCopy.headline).font(Typography.title1).foregroundStyle(Palette.primaryText)
                        Text(PhoneCopy.connect(appName: appName)).foregroundStyle(Palette.secondaryText)
                    }
                    start
                    if let failure, !isScanning { FailureNote(failure) }
                }
                .multilineTextAlignment(.center)
                .padding(Spacing.xLarge)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(.center, for: .alignment)
            .scrollBounceBehavior(.basedOnSize)
            .background(alignment: .top) { ColorSweep(height: Layout.welcomeSweep) }
            .background(Palette.page)
            .tint(Palette.accent)
            .bottomSheet(PhoneCopy.scan, isPresented: $isScanning) {
                PairingSheet(
                    appName: appName, isPairing: isPairing, failure: failure, onLink: onLink, scanner: scanner)
            }
        }

        private var start: some View {
            Button(isPairing ? PhoneCopy.pairing : PhoneCopy.getStarted) {
                isScanning = true
            }
            .buttonStyle(.glassProminent)
            .controlSize(.extraLarge)
            .tint(TileGround.copper.color)
            .disabled(isPairing)
        }
    }

    /// The camera, then how pairing goes, in one window; paired, the app itself takes the page's place.
    private struct PairingSheet<Scanner: View>: View {
        let appName: String
        let isPairing: Bool
        let failure: String?
        let onLink: (String) -> Void
        let scanner: (@escaping (String) -> Void) -> Scanner
        /// The camera is on: until it reads a code, and again when asked.
        @State private var isReading = true

        var body: some View {
            ScrollView {
                VStack(spacing: Spacing.large) {
                    ScanWindow(isReading: isReading) { window }
                    Text(PhoneCopy.whereTheCodeIs(appName: appName))
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .multilineTextAlignment(.center)
                }
                .padding(Spacing.large)
            }
            .scrollBounceBehavior(.basedOnSize)
            // The Camera app may have read the code instead.
            .onChange(of: isPairing) { if isPairing { isReading = false } }
        }

        @ViewBuilder private var window: some View {
            if isReading {
                scanner { link in
                    isReading = false
                    onLink(link)
                }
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
        PairingView(appName: "App", isPairing: false, failure: nil, onLink: { _ in }, scanner: { _ in Rectangle() })
    }
#endif

#if os(iOS)
    import SwiftUI
    import UI

    /// First open: how to pair, and the one thing to do.
    public struct PairingView<Scanner: View>: View {
        private let appName: String
        private let isPairing: Bool
        private let failure: String?
        private let scanner: (@escaping (String) -> Void) -> Scanner
        private let onLink: (String) -> Void
        @State private var isScanning = false
        /// The camera is on: until it reads a code, and again when asked.
        @State private var isReading = false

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
                    VStack(spacing: Spacing.small) {
                        AppMark(size: IconSize.xLarge)
                        Text(appName).font(Typography.title1)
                        Text(PhoneCopy.tagline).foregroundStyle(Palette.secondaryText)
                    }
                    NumberedSteps(PhoneCopy.steps(appName: appName))
                }
                .multilineTextAlignment(.center)
                .padding(Spacing.large)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(.center, for: .alignment)
            .safeAreaInset(edge: .bottom) { actions }
            .background(Palette.page)
            .tint(Palette.accent)
            .bottomSheet(PhoneCopy.scan, isPresented: $isScanning) { scanning }
        }

        /// The camera, then how pairing goes, in one window; paired, the app itself takes this page's place.
        private var scanning: some View {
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

        private var actions: some View {
            VStack(spacing: Spacing.medium) {
                if let failure, !isScanning { FailureNote(failure) }
                Button {
                    isReading = true
                    isScanning = true
                } label: {
                    Label(isPairing ? PhoneCopy.pairing : PhoneCopy.scan, systemImage: "qrcode.viewfinder")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.glassProminent)
                .controlSize(.extraLarge)
                .disabled(isPairing)
                Text(PhoneCopy.privacy).font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            .padding(Spacing.large)
        }
    }
#endif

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
                    VStack(alignment: .leading, spacing: Spacing.medium) {
                        ForEach(Array(PhoneCopy.steps(appName: appName).enumerated()), id: \.offset) { index, step in
                            Label(step, systemImage: "\(index + 1).circle.fill")
                        }
                    }
                }
                .multilineTextAlignment(.center)
                .padding(Spacing.large)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(.center, for: .alignment)
            .safeAreaInset(edge: .bottom) { actions }
            .background(Palette.page)
            .tint(Palette.accent)
            .sheet(isPresented: $isScanning) {
                scanner { link in
                    isScanning = false
                    onLink(link)
                }
                .ignoresSafeArea()
            }
        }

        private var actions: some View {
            VStack(spacing: Spacing.medium) {
                if let failure { FailureNote(failure) }
                Button {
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

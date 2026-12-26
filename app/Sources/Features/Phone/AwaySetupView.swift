#if os(iOS)
    import SwiftUI
    import UI

    /// How to reach the Mac from anywhere, a step at a time: what its bottom sheet shows.
    struct AwaySetupView: View {
        let appName: String
        @Environment(\.openURL) private var openURL

        var body: some View {
            ScrollView {
                VStack(alignment: .leading, spacing: Spacing.large) {
                    HStack(spacing: Spacing.medium) {
                        LogoTile(TailscaleApp.logo, size: IconSize.xLarge)
                        Text(PhoneCopy.awayMessage)
                            .font(Typography.body)
                            .foregroundStyle(Palette.secondaryText)
                    }
                    NumberedSteps(PhoneCopy.awaySteps(appName: appName))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(Spacing.large)
            }
            .safeAreaInset(edge: .bottom) {
                Button {
                    if let url = TailscaleApp.phoneDownload { openURL(url) }
                } label: {
                    Text(TailscaleApp.getTitle).frame(maxWidth: .infinity)
                }
                .buttonStyle(.glass)
                .controlSize(.extraLarge)
                .padding(Spacing.large)
            }
        }
    }

    #Preview("Away setup") {
        BottomSheet(PhoneCopy.awayTitle(appName: "App")) { AwaySetupView(appName: "App") }
    }
#endif

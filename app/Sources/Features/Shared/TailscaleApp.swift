import Foundation

/// The Tailscale app, which links a person's own devices: where it is and where it comes from.
enum TailscaleApp {
    static let logo = "tailscale"
    static let name = "Tailscale"
    static let openTitle = String(localized: "Open Tailscale")
    static let getTitle = String(localized: "Get Tailscale")
    /// Its Mac app from its website, then from the App Store.
    static let macBundleIds = ["io.tailscale.ipn.macsys", "io.tailscale.ipn.macos"]
    static let macDownload = URL(string: "https://tailscale.com/download/mac")
    static let phoneDownload = URL(string: "https://apps.apple.com/app/tailscale/id1470499037")
}

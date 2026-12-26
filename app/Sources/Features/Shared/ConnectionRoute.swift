import UI

/// The ways an iPhone reaches its Mac, named the same in both apps' Settings.
enum ConnectionRoute: CaseIterable {
    case home
    case away

    static let ready = String(localized: "Ready")

    var title: String {
        switch self {
        case .home: String(localized: "Home")
        case .away: String(localized: "Away")
        }
    }

    var detail: String {
        switch self {
        case .home:
            #if os(macOS)
                String(localized: "Same Wi-Fi as this Mac")
            #else
                String(localized: "Same Wi-Fi as your Mac")
            #endif
        case .away: String(localized: "Through Tailscale")
        }
    }

    var glyph: Glyph {
        switch self {
        case .home: .symbol("wifi")
        case .away: .logo(TailscaleApp.logo)
        }
    }
}

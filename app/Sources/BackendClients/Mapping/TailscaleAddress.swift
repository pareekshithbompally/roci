import Bindings

/// The backend's rule for the addresses Tailscale gives, for the apps that read their own.
public enum TailscaleAddress {
    public static func matches(_ address: String) -> Bool { isTailscaleAddress(address: address) }
}

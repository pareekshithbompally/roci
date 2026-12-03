/// Opens the app; the MCP relay calls it when the app's socket is down.
public protocol AppOpener: AnyObject, Sendable {
    func openApp() throws
}

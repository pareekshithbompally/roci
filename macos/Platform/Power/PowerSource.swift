import Foundation
import IOKit.ps

/// Whether this Mac is plugged in, and word of each change.
@MainActor
final class PowerSource {
    private let onChange: @MainActor () -> Void
    private var notification: CFRunLoopSource?

    init(onChange: @escaping @MainActor () -> Void) {
        self.onChange = onChange
        // The source is on the main run loop, and goes with this object.
        let changed: IOPowerSourceCallbackType = { context in
            guard let context else { return }
            let source = Unmanaged<PowerSource>.fromOpaque(context).takeUnretainedValue()
            MainActor.assumeIsolated { source.onChange() }
        }
        let context = Unmanaged.passUnretained(self).toOpaque()
        notification = IOPSCreateLimitedPowerNotification(changed, context)?.takeRetainedValue()
        if let notification { CFRunLoopAddSource(CFRunLoopGetMain(), notification, .defaultMode) }
    }

    isolated deinit {
        if let notification { CFRunLoopSourceInvalidate(notification) }
    }

    var isPluggedIn: Bool {
        let snapshot = IOPSCopyPowerSourcesInfo()?.takeRetainedValue()
        return IOPSGetProvidingPowerSourceType(snapshot)?.takeUnretainedValue() as String? == kIOPMACPowerKey
    }
}

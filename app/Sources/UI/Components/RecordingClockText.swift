import SwiftUI

/// A recording's time as it runs ("12:04"), ticking each second; still while paused. The dock, activity and menu use it.
public struct RecordingClockText: View {
    private let clock: MeetingDock.Clock

    public init(_ clock: MeetingDock.Clock) {
        self.clock = clock
    }

    public var body: some View {
        if clock.since == nil {
            Text(ClockText.format(clock.elapsed(at: .now)))
        } else {
            TimelineView(.periodic(from: .now, by: Motion.clockTick)) { context in
                Text(ClockText.format(clock.elapsed(at: context.date)))
            }
        }
    }
}

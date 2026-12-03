extension MeetingDetail {
    /// The list row for this meeting.
    public var row: Meeting {
        Meeting(
            id: id, title: title, inputSource: inputSource, status: status, calendarEventId: calendarEventId,
            calendarMeta: calendarMeta, createdAt: createdAt, updatedAt: updatedAt, categories: categories,
            recordingFilename: recordings.first?.filename, audioRemovedAt: audioRemovedAt)
    }
}

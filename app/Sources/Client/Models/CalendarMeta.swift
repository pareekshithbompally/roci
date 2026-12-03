import Foundation

/// What a meeting recorded from a calendar event keeps of it (`Meeting.calendarMeta`, the old app's JSON).
public struct CalendarMeta: Decodable, Sendable, Hashable {
    public struct Participant: Decodable, Sendable, Hashable {
        public var name: String?
        public var email: String?
        public var status: String?

        /// A participant stored as a bare name or as an object.
        public init(from decoder: any Decoder) throws {
            if let name = try? decoder.singleValueContainer().decode(String.self) {
                self.name = name
                return
            }
            let container = try decoder.container(keyedBy: CodingKeys.self)
            name = try container.decodeIfPresent(String.self, forKey: .name)
            email = try container.decodeIfPresent(String.self, forKey: .email)
            status = try container.decodeIfPresent(String.self, forKey: .status)
        }

        private enum CodingKeys: String, CodingKey {
            case name, email, status
        }

        /// The name, else the address; nil when both are blank.
        public var label: String? {
            [name, email].compactMap { $0?.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty }
        }
    }

    public var scheduledTitle: String?
    public var participants: [Participant]
    public var scheduledStart: String?
    public var scheduledEnd: String?
    public var meetingUrl: String?

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        scheduledTitle = try container.decodeIfPresent(String.self, forKey: .scheduledTitle)
        participants = (try? container.decodeIfPresent([Participant].self, forKey: .participants)) ?? []
        scheduledStart = try container.decodeIfPresent(String.self, forKey: .scheduledStart)
        scheduledEnd = try container.decodeIfPresent(String.self, forKey: .scheduledEnd)
        meetingUrl = try container.decodeIfPresent(String.self, forKey: .meetingUrl)
    }

    private enum CodingKeys: String, CodingKey {
        case scheduledTitle, participants, scheduledStart, scheduledEnd, meetingUrl
    }

    /// Parses stored metadata; nil when missing or malformed.
    public static func parse(_ text: String?) -> CalendarMeta? {
        guard let text else { return nil }
        return try? JSONDecoder().decode(CalendarMeta.self, from: Data(text.utf8))
    }
}

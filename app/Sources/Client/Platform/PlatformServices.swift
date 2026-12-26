/// The Apple frameworks the backend uses, as the Mac app provides them.
public struct PlatformServices: Sendable {
    public var onDeviceModel: (any OnDeviceModel)?
    public var speechRecognizer: (any SpeechRecognizer)?
    public var duplexAudio: (any DuplexAudio)?
    public var pdfReader: (any PDFTextReader)?
    public var calendar: (any CalendarStore)?
    public var notes: (any NotesStore)?
    public var notices: (any NoticeCenter)?
    public var pairing: (any PairingNetwork)?

    public init(
        onDeviceModel: (any OnDeviceModel)? = nil, speechRecognizer: (any SpeechRecognizer)? = nil,
        duplexAudio: (any DuplexAudio)? = nil, pdfReader: (any PDFTextReader)? = nil,
        calendar: (any CalendarStore)? = nil,
        notes: (any NotesStore)? = nil, notices: (any NoticeCenter)? = nil,
        pairing: (any PairingNetwork)? = nil
    ) {
        self.onDeviceModel = onDeviceModel
        self.speechRecognizer = speechRecognizer
        self.duplexAudio = duplexAudio
        self.pdfReader = pdfReader
        self.calendar = calendar
        self.notes = notes
        self.notices = notices
        self.pairing = pairing
    }
}

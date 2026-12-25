import Bindings
import Client
import Foundation

extension Capabilities {
    init(_ value: Bindings.Capabilities) {
        self.init(
            appleOnDeviceModel: value.appleOnDeviceModel,
            appleSpeech: value.appleSpeech,
            voiceConversation: value.voiceConversation,
            documentReader: value.documentReader,
            calendar: value.calendar,
            notifications: value.notifications,
            callDetection: value.callDetection,
            llamaServer: value.llamaServer,
            localEmbeddingModel: value.localEmbeddingModel,
            systemAudio: value.systemAudio,
            mcp: value.mcp
        )
    }
}

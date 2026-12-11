import Bindings

extension ChatAttachment {
    var bindings: Bindings.ChatAttachment {
        Bindings.ChatAttachment(
            path: path, mediaType: mediaType, filename: filename, sendWhole: sendWhole, keep: keep, pictures: pictures)
    }
}

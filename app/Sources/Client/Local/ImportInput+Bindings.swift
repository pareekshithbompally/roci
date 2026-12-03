import Bindings

extension ImportInput {
    var bindings: Bindings.ImportInput {
        Bindings.ImportInput(title: title, audioPath: audioPath, transcript: transcript, createdAt: createdAt?.unixMs)
    }
}

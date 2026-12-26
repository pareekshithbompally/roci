import Bindings
import Client

extension RunChoices {
    var bindings: Bindings.RunChoices {
        .init(model: model?.bindings, languages: languages, note: note)
    }
}

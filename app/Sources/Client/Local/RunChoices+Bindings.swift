import Bindings

extension RunChoices {
    var bindings: Bindings.RunChoices {
        .init(model: model?.bindings, languages: languages, names: names, note: note)
    }
}

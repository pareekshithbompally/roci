import Bindings
import Client
import Foundation

extension ModelChoices {
    init(_ value: Bindings.GroupedChoices) {
        self.init(groups: value.groups.map(ModelChoiceGroup.init))
    }
}

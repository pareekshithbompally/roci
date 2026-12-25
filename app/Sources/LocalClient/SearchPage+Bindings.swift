import Bindings
import Client

extension SearchPage {
    init(_ value: Bindings.SearchPage) {
        self.init(hits: value.hits.map(TextHit.init), next: value.next)
    }
}

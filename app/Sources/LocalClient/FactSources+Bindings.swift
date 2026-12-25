import Bindings
import Client
import Foundation

extension FactSources {
    init(_ value: Bindings.FactSources) {
        self.init(
            input: FactSource(value.input),
            output: FactSource(value.output),
            tools: FactSource(value.tools),
            reasoning: FactSource(value.reasoning),
            contextTokens: FactSource(value.contextTokens)
        )
    }
}

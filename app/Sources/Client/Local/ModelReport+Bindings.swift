import Bindings
import Foundation

extension ModelReport {
    init(_ value: Bindings.ModelReport) {
        self.init(
            input: value.input.map { $0.map(Modality.init) },
            output: value.output.map { $0.map(Modality.init) },
            tools: value.tools,
            reasoning: value.reasoning,
            contextTokens: value.contextTokens.map { Int($0) }
        )
    }
}

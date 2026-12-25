import Bindings
import Client
import Foundation

extension ModelProfile {
    init(_ value: Bindings.ModelProfile) {
        self.init(
            input: value.input.map(Modality.init),
            output: value.output.map(Modality.init),
            tools: value.tools,
            reasoning: value.reasoning,
            contextTokens: value.contextTokens.map { Int($0) },
            known: value.known,
            sourceOf: FactSources(value.sourceOf),
            correctedInputs: value.correctedInputs.map(Modality.init),
            correctedOutputs: value.correctedOutputs.map(Modality.init)
        )
    }
}

import Bindings
import Foundation

extension ModelOverrides {
    init(_ value: Bindings.ModelOverrides) {
        self.init(
            vision: value.vision,
            audio: value.audio,
            pdf: value.pdf,
            tools: value.tools,
            reasoning: value.reasoning
        )
    }
}

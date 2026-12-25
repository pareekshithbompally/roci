import Foundation
import Testing

@testable import UI

struct DocumentPlaceTests {
    /// A quote is found however the page breaks its lines, and words that aren't there mark nothing.
    @Test func aQuoteIsFoundWhateverTheSpacesBetweenItsWords() {
        let page = "Store dry.\nA café swap\u{A0}takes\n  12 minutes. A café swap is free." as NSString
        let found = { (quote: String) in
            DocumentPlace(page: 1, quote: quote).quoteRange(in: page as String).map { page.substring(with: $0) }
        }
        #expect(found("A café swap takes 12 minutes.") == "A café swap\u{A0}takes\n  12 minutes.")
        #expect(found("A café swap is free.") == "A café swap is free.")
        #expect(found("A café swap takes 15 minutes.") == nil)
        #expect(found(" ") == nil)
    }
}

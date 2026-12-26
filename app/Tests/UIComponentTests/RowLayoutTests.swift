import CoreGraphics
import Testing

@testable import UI

/// Where a page's row puts its parts.
@Suite struct RowLayoutTests {
    // T1: whatever else a row holds, its title keeps its room and no part runs over another.
    @Test(
        arguments: [
            (1_040, false), (892, false), (720, false), (719, true), (640, true), (528, true), (480, true), (340, true),
        ] as [(CGFloat, Bool)])
    func aTitleAlwaysKeepsItsRoom(width: CGFloat, isStacked: Bool) {
        let full = RowShape.Needs(context: 400, fact: 400, when: 400, details: 28)
        for share in [Layout.rowTitleShare, Layout.rowEvenShare] {
            let shape = RowShape(width: width, share: share, needs: full)
            #expect(shape.isStacked == isStacked)
            #expect(shape.title.width >= 120)
            #expect(shape.context.width > 0)
            #expect(shape.context.end < shape.fact.start)
            #expect(shape.when.end == width)
            if isStacked {
                #expect(shape.title.end < shape.when.start)
            } else {
                #expect(shape.title.end < shape.context.start && shape.fact.end < shape.when.start)
            }
        }
    }

    // T1: a row without its context keeps its columns, so a list with and without one stays in line.
    @Test func aMissingContextLeavesItsPlaceEmpty() {
        let width = Layout.pageWideColumn
        let full = RowShape(
            width: width, share: Layout.rowTitleShare, needs: .init(context: 60, fact: 40, when: 90, details: 28))
        let bare = RowShape(
            width: width, share: Layout.rowTitleShare, needs: .init(context: nil, fact: 40, when: 90, details: 28))
        #expect(bare.title == full.title)
        #expect(bare.fact == full.fact)
    }
}

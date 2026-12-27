#if os(iOS)
    import UIKit

    /// Where each key of a page stands, and what it shows.
    struct KeyLayout: Equatable {
        struct Placed: Equatable {
            enum Face: Equatable {
                case text(String)
                case symbol(String)
                case blank
            }

            let key: KeyboardKey
            let face: Face
            /// What VoiceOver calls it.
            let name: String
            let frame: CGRect

            /// The character it types; nil for a key that acts.
            var character: String? {
                if case .type(let character, _) = key { character } else { nil }
            }
        }

        let keys: [Placed]
        /// Where iOS's globe goes, when the keyboard needs its own.
        let globe: CGRect?
        private let metrics: KeyboardMetrics
        private let letterWidth: CGFloat

        init(
            face: KeyTyping.Face, words: DictationKeyboard.Words, width: CGFloat, metrics: KeyboardMetrics,
            hasGlobe: Bool
        ) {
            let columns = CGFloat(KeyTyping.columns)
            letterWidth = (width - 2 * metrics.side - (columns - 1) * metrics.gap) / columns
            self.metrics = metrics
            let maker = Maker(face: face, words: words, width: width, metrics: metrics, letterWidth: letterWidth)
            keys = maker.characters() + maker.besideThirdRow() + maker.lastRow(hasGlobe: hasGlobe)
            globe = hasGlobe ? maker.globe : nil
        }

        /// The key at `point`; between two, the nearer.
        func findKey(at point: CGPoint) -> Placed? {
            keys.min { Self.distance(from: point, to: $0.frame) < Self.distance(from: point, to: $1.frame) }
        }

        /// `point` in letter keys across and rows down from the middle of the first key.
        func place(_ point: CGPoint) -> SIMD2<Double> {
            SIMD2(
                (point.x - metrics.side - letterWidth / 2) / pitch,
                (point.y - metrics.cap / 2) / (metrics.cap + metrics.rowGap))
        }

        /// From one letter key to the next.
        var pitch: CGFloat { letterWidth + metrics.gap }

        private static func distance(from point: CGPoint, to frame: CGRect) -> CGFloat {
            let x = max(frame.minX - point.x, 0, point.x - frame.maxX)
            let y = max(frame.minY - point.y, 0, point.y - frame.maxY)
            return x * x + y * y
        }
    }

    /// Lays a page out, row by row.
    private struct Maker {
        let face: KeyTyping.Face
        let words: DictationKeyboard.Words
        let width: CGFloat
        let metrics: KeyboardMetrics
        let letterWidth: CGFloat

        /// Letters keep one width; the third row's few signs fill the letters' place.
        func characters() -> [KeyLayout.Placed] {
            face.page.rows.enumerated().flatMap { row, characters in
                let isFilled = row == 2
                let count = CGFloat(characters.count)
                let space = isFilled ? span(of: KeyTyping.thirdRowColumns) : span(of: count)
                let each = isFilled ? (space - (count - 1) * metrics.gap) / count : letterWidth
                return characters.enumerated().map { column, character in
                    let x = (width - space) / 2 + CGFloat(column) * (each + metrics.gap)
                    let shown = face.shift == .off ? character : character.uppercased()
                    return KeyLayout.Placed(
                        key: .type(character, at: .zero), face: .text(shown), name: shown,
                        frame: frame(row: row, x: x, width: each))
                }
            }
        }

        /// Shift with the letters, the other characters with the rest; and delete.
        func besideThirdRow() -> [KeyLayout.Placed] {
            let side = metrics.sideKey * letterWidth
            let turn = frame(row: 2, x: metrics.side, width: side)
            let first =
                switch face.page {
                case .letters:
                    KeyLayout.Placed(
                        key: .shift, face: .symbol(shiftSymbol), name: String(localized: "Shift"), frame: turn)
                case .numbers: page(.symbols, turn)
                case .symbols: page(.numbers, turn)
                }
            let delete = KeyLayout.Placed(
                key: .delete, face: .symbol("delete.left"), name: words.delete,
                frame: frame(row: 2, x: width - metrics.side - side, width: side))
            return [first, delete]
        }

        func lastRow(hasGlobe: Bool) -> [KeyLayout.Placed] {
            let end = width - metrics.side - footWidth
            let start = metrics.side + footWidth + metrics.gap
            return [
                page(face.page == .letters ? .numbers : .letters, hasGlobe ? footHalf(0) : foot(x: metrics.side)),
                KeyLayout.Placed(
                    key: .space, face: .blank, name: words.space,
                    frame: frame(row: 3, x: start, width: end - metrics.gap - start)),
                KeyLayout.Placed(
                    key: .newLine, face: .symbol("return.left"), name: words.newLine, frame: foot(x: end)),
            ]
        }

        var globe: CGRect { footHalf(1) }

        private var footWidth: CGFloat { metrics.footKey * (letterWidth + metrics.gap) - metrics.gap }

        private func foot(x: CGFloat) -> CGRect { frame(row: 3, x: x, width: footWidth) }

        private func footHalf(_ index: CGFloat) -> CGRect {
            let half = (footWidth - metrics.gap) / 2
            return frame(row: 3, x: metrics.side + index * (half + metrics.gap), width: half)
        }

        /// How wide `count` letter keys are.
        private func span(of count: CGFloat) -> CGFloat { count * (letterWidth + metrics.gap) - metrics.gap }

        private func frame(row: Int, x: CGFloat, width: CGFloat) -> CGRect {
            CGRect(x: x, y: CGFloat(row) * (metrics.cap + metrics.rowGap), width: width, height: metrics.cap)
        }

        private func page(_ page: KeyTyping.Page, _ frame: CGRect) -> KeyLayout.Placed {
            let (sign, name) =
                switch page {
                case .letters: ("ABC", String(localized: "Letters"))
                case .numbers: ("123", String(localized: "Numbers"))
                case .symbols: ("#+=", String(localized: "Symbols"))
                }
            return KeyLayout.Placed(key: .page(page), face: .text(sign), name: name, frame: frame)
        }

        private var shiftSymbol: String {
            switch face.shift {
            case .off: "shift"
            case .once: "shift.fill"
            case .locked: "capslock.fill"
            }
        }
    }
#endif

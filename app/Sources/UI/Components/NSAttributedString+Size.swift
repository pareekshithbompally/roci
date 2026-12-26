import SwiftUI

extension NSAttributedString {
    /// The size of the words in `width`, or on their own lines when it is unbounded; measured no further than `tallest`.
    func size(fitting width: CGFloat, tallest: CGFloat = .greatestFiniteMagnitude) -> CGSize {
        guard width > 0 else { return .zero }
        let room = CGSize(width: width.isFinite ? width : .greatestFiniteMagnitude, height: tallest)
        let used = boundingRect(with: room, options: [.usesLineFragmentOrigin, .usesFontLeading], context: nil)
        return CGSize(width: width.isFinite ? width : used.width.rounded(.up), height: used.height.rounded(.up))
    }
}

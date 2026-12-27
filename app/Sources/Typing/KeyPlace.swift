/// A place on the letter keys, in keys across and rows down from the middle of q. Every iPhone's keyboard is the same in it.
public typealias KeyPlace = SIMD2<Double>

/// Where the letters are.
enum LetterKeys {
    static let rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
    /// How far each row starts from the first, in keys.
    private static let shifts = [0, 0.5, 1.5]
    static let letters = Array(UInt8(ascii: "a")...UInt8(ascii: "z"))
    static let apostrophe = UInt8(ascii: "'")

    /// The middle of each letter's key, a to z.
    private static let places: [KeyPlace] = {
        var places = [KeyPlace](repeating: .zero, count: letters.count)
        for (row, keys) in rows.enumerated() {
            for (column, key) in keys.utf8.enumerated() {
                places[Int(key - letters[0])] = KeyPlace(shifts[row] + Double(column), Double(row))
            }
        }
        return places
    }()

    /// Nil for what isn't a letter from a to z.
    static func place(of letter: UInt8) -> KeyPlace? {
        guard letter >= letters[0], letter <= letters[letters.count - 1] else { return nil }
        return places[Int(letter - letters[0])]
    }
}

extension KeyPlace {
    var squaredLength: Double { (self * self).sum() }
    var length: Double { squaredLength.squareRoot() }
}

import Foundation

extension Bundle {
    /// A name the build wrote into Info.plist.
    func string(_ key: String) -> String { object(forInfoDictionaryKey: key) as? String ?? "" }
}

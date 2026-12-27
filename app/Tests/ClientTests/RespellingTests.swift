import Client
import Testing

/// The keyboard spells as the backend does (`transcription/vocabulary.rs`).
@Suite struct RespellingTests {
    private let respelling = Respelling([
        VocabularyTerm(term: "Kubernetes", soundsLike: ["cooper netties", " cooper "]),
        VocabularyTerm(term: "Priya", soundsLike: ["pria", "प्रिय"]),
        VocabularyTerm(term: "Roci", soundsLike: ["", "rosy"]),
    ])

    @Test(arguments: [
        ("Cooper Netties is up, cooper too.", "Kubernetes is up, Kubernetes too."),
        ("Ask PRIA about prias.", "Ask Priya about prias."),
        ("rosy, cosyrosy", "Roci, cosyrosy"),
        // A vowel sign goes on the word: it isn't that spelling.
        ("प्रिया और प्रिय।", "प्रिया और Priya।"),
        ("", ""),
    ])
    func wholeWordsBecomeTheirTerms(heard: String, written: String) {
        #expect(respelling.apply(to: heard) == written)
    }
}

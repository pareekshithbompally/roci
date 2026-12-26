import Client
import Testing

@testable import Features

@Suite struct ConnectionProblemTests {
    private struct Case {
        let connection: ConnectionState
        let network: NetworkAccess
        let worksAway: Bool?
        let problem: ConnectionProblem?
    }

    /// P4: how the connection, the network and the Mac's addresses add up to what the iPhone says.
    @Test func eachSituationHasItsOneProblem() {
        let cases = [
            Case(connection: .connected, network: .local, worksAway: false, problem: nil),
            Case(connection: .connected, network: .cellular, worksAway: true, problem: nil),
            Case(connection: .connecting, network: .local, worksAway: false, problem: nil),
            Case(connection: .connecting, network: .cellular, worksAway: true, problem: nil),
            Case(connection: .connecting, network: .cellular, worksAway: false, problem: .onlyAtHome),
            Case(connection: .unreachable, network: .cellular, worksAway: false, problem: .onlyAtHome),
            // Never said, or it does work away: the network isn't the reason.
            Case(connection: .unreachable, network: .cellular, worksAway: nil, problem: .unreachable),
            Case(connection: .unreachable, network: .cellular, worksAway: true, problem: .unreachable),
            Case(connection: .unreachable, network: .local, worksAway: false, problem: .unreachable),
            // The connection doesn't know yet that the network went.
            Case(connection: .connected, network: .none, worksAway: true, problem: .offline),
            Case(connection: .unreachable, network: .none, worksAway: false, problem: .offline),
            // What the Mac answered stays true offline.
            Case(connection: .unpaired, network: .none, worksAway: nil, problem: .unpaired),
            Case(connection: .deviceOutdated, network: .local, worksAway: nil, problem: .deviceOutdated),
            Case(connection: .computerOutdated, network: .local, worksAway: nil, problem: .computerOutdated),
        ]
        for sample in cases {
            let found = ConnectionProblem(sample.connection, network: sample.network, worksAway: sample.worksAway)
            #expect(found == sample.problem, "\(sample)")
        }
    }
}

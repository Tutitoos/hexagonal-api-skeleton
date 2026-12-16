import Core
import Foundation
import TestSupport
import Testing

@testable import Infrastructure

@Suite struct URLSessionRemoteTodosTests {
    static let secret = "tok-fixture-9f3a1c"

    private func remote(for host: String) throws -> URLSessionRemoteTodos {
        URLSessionRemoteTodos(
            endpoint: try ServerEndpoint("https://\(host)/"), configuration: .stubbed())
    }

    private func token() throws -> AccessToken {
        try AccessToken(Self.secret)
    }

    @Test func sendsTheTokenOnlyInTheAuthorizationHeader() async throws {
        let host = StubHTTP.uniqueHost()
        StubHTTP.register(host) { _ in .respond(status: 200, body: Data(#"{"todos":[]}"#.utf8)) }

        _ = try await remote(for: host).sync([try makeTodo(1)], token: try token())

        let sent = try #require(StubHTTP.requests(to: host).first)
        #expect(sent.method == "POST")
        #expect(sent.url == "https://\(host)/v1/todos/sync")
        #expect(sent.authorization == "Bearer \(Self.secret)")
        #expect(sent.contentType == "application/json")
        #expect(!sent.url.contains(Self.secret))
        #expect(!String(decoding: sent.body, as: UTF8.self).contains(Self.secret))
    }

    @Test func everyRequestCarriesTheConfiguredTimeout() async throws {
        let host = StubHTTP.uniqueHost()
        StubHTTP.register(host) { _ in .respond(status: 200, body: Data(#"{"todos":[]}"#.utf8)) }

        _ = try await remote(for: host).sync([], token: try token())

        let sent = try #require(StubHTTP.requests(to: host).first)
        #expect(sent.timeout == URLSessionRemoteTodos.requestTimeout)
    }

    @Test func doesNotFollowRedirects() async throws {
        let host = StubHTTP.uniqueHost()
        let elsewhere = StubHTTP.uniqueHost()
        StubHTTP.register(host) { _ in
            .respond(status: 302, headers: ["Location": "https://\(elsewhere)/v1/todos/sync"])
        }
        StubHTTP.register(elsewhere) { _ in .respond(status: 200, body: Data(#"{"todos":[]}"#.utf8))
        }

        await #expect(throws: DomainError.remoteRejected) {
            _ = try await remote(for: host).sync([], token: try token())
        }
        #expect(StubHTTP.requests(to: host).count == 1)
        #expect(StubHTTP.requests(to: elsewhere).isEmpty)
    }

    @Test(arguments: [
        (403, DomainError.remoteRejected),
        (404, DomainError.remoteRejected),
        (503, DomainError.remoteUnavailable),
    ])
    func mapsFailureStatusesWithoutEchoingTheBody(status: Int, expected: DomainError) async throws {
        let host = StubHTTP.uniqueHost()
        let echoed = Data("echo \(Self.secret) private title".utf8)
        StubHTTP.register(host) { _ in .respond(status: status, body: echoed) }

        await #expect(throws: expected) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }

    @Test func aRejectedTokenAsksForSignInAgain() async throws {
        let host = StubHTTP.uniqueHost()
        StubHTTP.register(host) { _ in .respond(status: 401, body: Data()) }

        await #expect(throws: DomainError.notAuthenticated) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }

    @Test func transportFailuresBecomeRemoteUnavailable() async throws {
        let host = StubHTTP.uniqueHost()
        StubHTTP.register(host) { _ in .fail(.notConnectedToInternet) }

        await #expect(throws: DomainError.remoteUnavailable) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }

    @Test func cancellationWhileWaitingMapsToCancelled() async throws {
        let host = StubHTTP.uniqueHost()
        let (started, begin) = AsyncStream<Void>.makeStream()
        StubHTTP.register(host) { _ in
            begin.yield(())
            return .hang
        }
        let client = try remote(for: host)
        let task = Task { try await client.sync([], token: try AccessToken(Self.secret)) }

        var waiting = started.makeAsyncIterator()
        _ = await waiting.next()
        task.cancel()

        await #expect(throws: DomainError.cancelled) {
            _ = try await task.value
        }
    }

    @Test func rejectsAResponseThatDeclaresATooLargeBody() async throws {
        let host = StubHTTP.uniqueHost()
        let declared = URLSessionRemoteTodos.maxResponseBytes + 1
        StubHTTP.register(host) { _ in
            .respond(status: 200, headers: ["Content-Length": "\(declared)"])
        }

        await #expect(throws: DomainError.remoteResponseTooLarge) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }

    @Test func stopsReadingAStreamThatExceedsTheBound() async throws {
        let host = StubHTTP.uniqueHost()
        let oversized = Data(repeating: 0x20, count: URLSessionRemoteTodos.maxResponseBytes + 1)
        StubHTTP.register(host) { _ in .respond(status: 200, body: oversized) }

        await #expect(throws: DomainError.remoteResponseTooLarge) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }

    @Test func mapsServerTodosToDomainValues() async throws {
        let host = StubHTTP.uniqueHost()
        let body =
            #"{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"  Ship it ","createdAt":1800000000.25,"completedAt":1800000100.5}]}"#
        StubHTTP.register(host) { _ in .respond(status: 200, body: Data(body.utf8)) }
        let expected = try Todo(
            id: fixedUUID(7),
            title: "Ship it",
            createdAt: Date(timeIntervalSince1970: 1_800_000_000.25),
            state: .completed(at: Date(timeIntervalSince1970: 1_800_000_100.5))
        )

        let todos = try await remote(for: host).sync([], token: try token())

        #expect(todos == [expected])
    }

    @Test(arguments: [
        "not json",
        #"{"todos":[{"id":"nope","title":"x","createdAt":1}]}"#,
        #"{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"   ","createdAt":1}]}"#,
        #"{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"x","createdAt":1,"completedAt":"yesterday"}]}"#,
    ])
    func rejectsMalformedOrInvalidTodos(body: String) async throws {
        let host = StubHTTP.uniqueHost()
        StubHTTP.register(host) { _ in .respond(status: 200, body: Data(body.utf8)) }

        await #expect(throws: DomainError.remoteResponseInvalid) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }

    @Test func rejectsMoreTodosThanTheLimit() async throws {
        let host = StubHTTP.uniqueHost()
        let items = (1...(TodoLimits.maxCount + 1)).map {
            #"{"id":"\#(fixedUUID($0).uuidString)","title":"t","createdAt":1}"#
        }
        let body = #"{"todos":[\#(items.joined(separator: ","))]}"#
        StubHTTP.register(host) { _ in .respond(status: 200, body: Data(body.utf8)) }

        await #expect(throws: DomainError.remoteResponseInvalid) {
            _ = try await remote(for: host).sync([], token: try token())
        }
    }
}

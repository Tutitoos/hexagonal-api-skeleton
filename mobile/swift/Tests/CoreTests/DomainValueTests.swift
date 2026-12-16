import Core
import Foundation
import TestSupport
import Testing

@Suite struct TodoTests {
    @Test(arguments: [
        ("  Buy milk  ", "Buy milk"),
        ("Call Ana\u{00E9}", "Call Ana\u{00E9}"),
        (String(repeating: "a", count: 200), String(repeating: "a", count: 200)),
    ])
    func acceptsAndTrimsValidTitles(input: String, expected: String) throws {
        let todo = try Todo(id: fixedUUID(1), title: input, createdAt: fixtureEpoch)
        #expect(todo.title == expected)
    }

    @Test(arguments: [
        "",
        " \n\t ",
        String(repeating: "a", count: 201),
        "first line\nsecond line",
        "bell\u{0007}",
        "bidi\u{202E}override",
        "zero\u{200B}width",
    ])
    func rejectsInvalidTitles(input: String) {
        #expect(throws: DomainError.invalidTitle) {
            _ = try Todo(id: fixedUUID(1), title: input, createdAt: fixtureEpoch)
        }
    }

    @Test func completingKeepsTheFirstCompletionTime() throws {
        var todo = try makeTodo(1)
        todo.complete(at: fixtureEpoch)
        todo.complete(at: fixtureEpoch.addingTimeInterval(60))
        #expect(todo.state == .completed(at: fixtureEpoch))
    }
}

@Suite struct AccessTokenTests {
    @Test(arguments: ["abc", "a.b-c_d~e+f/g=", String(repeating: "t", count: 4_096)])
    func acceptsToken68(raw: String) throws {
        #expect(try AccessToken(raw).bearerValue == raw)
    }

    @Test(arguments: [
        "",
        " ",
        "has space",
        "line\r\nHeader: injected",
        "quote\"",
        "h\u{00E9}llo",
        "tab\tinside",
        "a,b",
        String(repeating: "t", count: 4_097),
    ])
    func rejectsBytesThatCouldReachAHeader(raw: String) {
        #expect(throws: DomainError.invalidToken) {
            _ = try AccessToken(raw)
        }
    }

    @Test func printingNeverShowsTheSecret() throws {
        let secret = "tok-fixture-9f3a1c"
        let token = try AccessToken(secret)
        #expect(!"\(token)".contains(secret))
        #expect(!String(describing: token).contains(secret))
        #expect(!String(reflecting: token).contains(secret))
    }
}

@Suite struct ServerEndpointTests {
    @Test(arguments: [
        "https://api.example.com",
        "https://api.example.com:8443/v1",
        "HTTPS://API.EXAMPLE.COM",
    ])
    func acceptsHTTPS(raw: String) throws {
        _ = try ServerEndpoint(raw)
    }

    @Test(arguments: [
        "http://api.example.com",
        "http://192.168.1.10:8080",
        "http://localhost.evil.example",
        "ftp://api.example.com",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://",
        "https:/$()/api",
        "$(API_BASE_URL)",
        "https://user:secret@api.example.com",
        "https://api.example.com?next=https://evil.example",
        "https://api.example.com#fragment",
        "https://api.example.com\n",
        "",
    ])
    func rejectsUnsafeEndpoints(raw: String) {
        #expect(throws: DomainError.invalidEndpoint) {
            _ = try ServerEndpoint(raw, allowsLoopbackHTTP: true)
        }
    }

    @Test(arguments: ["http://localhost:8080", "http://127.0.0.1:8080"])
    func allowsCleartextOnlyForLoopbackWhenOptedIn(raw: String) throws {
        #expect(throws: DomainError.invalidEndpoint) {
            _ = try ServerEndpoint(raw)
        }
        _ = try ServerEndpoint(raw, allowsLoopbackHTTP: true)
    }
}

@Suite struct DeepLinkTests {
    @Test func parsesTheTwoAllowedRoutes() {
        #expect(DeepLink("todos://list") == .list)
        #expect(
            DeepLink("todos://todo/00000000-0000-0000-0000-000000000007") == .todo(id: fixedUUID(7))
        )
    }

    @Test(arguments: [
        "todos://list/",
        "todos://LIST",
        "todos://todo/",
        "todos://todo/not-a-uuid",
        "todos://todo/00000000-0000-0000-0000-000000000007/extra",
        "todos://todo/00000000-0000-0000-0000-000000000007?x=1",
        "todos://list?next=https://evil.example",
        "todos://list#fragment",
        "todos://user@list",
        "todos://list:443",
        "todos://evil.example/list",
        "todos://todo%2F00000000-0000-0000-0000-000000000007",
        "todos://todo/%30000000-0000-0000-0000-000000000007",
        "todos://todo//00000000-0000-0000-0000-000000000007",
        "todos://todo/../list",
        "todos:list",
        "todos:///list",
        "https://list",
        "todos://",
        "todos://list\n",
        "todos://list\u{0}",
        "todos://l\u{0130}st",
        " todos://list",
        "todos://todo/" + String(repeating: "0", count: 200),
    ])
    func rejectsEverythingElse(raw: String) {
        #expect(DeepLink(raw) == nil)
    }
}

@Suite struct DomainErrorTests {
    @Test func codesAreUniqueSnakeCaseIdentifiers() {
        let codes = DomainError.allCases.map(\.code)
        #expect(Set(codes).count == codes.count)
        #expect(codes.allSatisfy { code in code.allSatisfy { $0.isLowercase || $0 == "_" } })
    }
}

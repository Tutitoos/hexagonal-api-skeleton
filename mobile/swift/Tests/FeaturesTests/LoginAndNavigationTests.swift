import Core
import Foundation
import TestSupport
import Testing

@testable import Features

@Suite struct LoginViewModelTests {
    @Test func aValidTokenIsStoredClearedFromTheFieldAndSignalsSuccess() async throws {
        let credentials = FakeCredentials()
        var signedIn = false
        let model = LoginViewModel(
            services: makeServices(credentials: credentials),
            onSignedIn: { signedIn = true }
        )
        model.token = "tok-fixture-9f3a1c"

        await model.submit()

        #expect(await credentials.token()?.bearerValue == "tok-fixture-9f3a1c")
        #expect(model.token.isEmpty)
        #expect(model.phase == .idle)
        #expect(signedIn)
    }

    @Test func aMalformedTokenFailsWithoutSignalingSuccess() async throws {
        let credentials = FakeCredentials()
        var signedIn = false
        let model = LoginViewModel(
            services: makeServices(credentials: credentials),
            onSignedIn: { signedIn = true }
        )
        model.token = "bad token"

        await model.submit()

        #expect(model.phase == .failed(.invalidToken))
        #expect(model.token.isEmpty)
        #expect(await credentials.token() == nil)
        #expect(!signedIn)
    }
}

@Suite struct AppModelTests {
    @Test func aTodoLinkOpensThatTodo() throws {
        let model = AppModel(services: makeServices())

        model.handle(
            url: try #require(URL(string: "todos://todo/00000000-0000-0000-0000-000000000007")))

        #expect(model.path == [.todo(fixedUUID(7))])
    }

    @Test func aListLinkReturnsToTheRoot() throws {
        let model = AppModel(services: makeServices())
        model.path = [.login]

        model.handle(url: try #require(URL(string: "todos://list")))

        #expect(model.path.isEmpty)
    }

    @Test(arguments: [
        "https://evil.example/todo",
        "todos://list/../x",
        "todos://todo/not-a-uuid",
        "todos:list",
    ])
    func anUnacceptedLinkChangesNothing(raw: String) throws {
        let model = AppModel(services: makeServices())
        model.path = [.login]

        model.handle(url: try #require(URL(string: raw)))

        #expect(model.path == [.login])
    }

    @Test func showingSignInTwiceDoesNotStackIt() {
        let model = AppModel(services: makeServices())

        model.showLogin()
        model.showLogin()

        #expect(model.path == [.login])
    }

    @Test func finishingSignInReturnsToTheList() {
        let model = AppModel(services: makeServices())
        model.showLogin()

        model.finishSignIn()

        #expect(model.path.isEmpty)
    }
}

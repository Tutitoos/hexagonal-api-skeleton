import Core
import Observation

@Observable
public final class LoginViewModel {
    public enum Phase: Equatable, Sendable {
        case idle
        case saving
        case failed(DomainError)
    }

    /// The typed secret. It is cleared as soon as a save is attempted.
    /// shortcut: sign-in takes a pasted bearer token, not an OAuth or OIDC flow, move to an authorization-code flow once the server issues one.
    public var token = ""
    public private(set) var phase: Phase = .idle

    private let services: AppServices
    private let onSignedIn: () -> Void

    public init(services: AppServices, onSignedIn: @escaping () -> Void) {
        self.services = services
        self.onSignedIn = onSignedIn
    }

    public func submit() async {
        let candidate = token
        token = ""
        phase = .saving
        do {
            try await services.signIn.execute(token: candidate)
        } catch {
            phase = .failed(error)
            return
        }
        phase = .idle
        onSignedIn()
    }
}

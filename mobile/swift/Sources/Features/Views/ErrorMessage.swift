import Core
import SwiftUI

/// User-facing text for each domain error. Exhaustive on purpose: a new error code must get a message.
enum ErrorMessage {
    static func text(for error: DomainError) -> String {
        switch error {
        case .invalidTitle: "Enter a title of up to 200 characters, without line breaks."
        case .tooManyTodos: "This list has reached its limit."
        case .todoNotFound: "That task no longer exists."
        case .invalidToken: "That token is not valid. Paste it again from the server."
        case .invalidEndpoint: "The server address is not valid."
        case .notAuthenticated: "Sign in to sync."
        case .remoteUnavailable:
            "The server could not be reached. Your changes are saved on this device."
        case .remoteRejected: "The server rejected the request. Sign in again."
        case .remoteResponseInvalid, .remoteResponseTooLarge:
            "The server sent a response the app cannot use."
        case .storageUnavailable: "Tasks could not be saved on this device."
        case .storageCorrupt, .storageVersionUnsupported: "Saved tasks could not be read."
        case .cancelled: "The operation was cancelled."
        case .unexpected: "Something went wrong."
        }
    }
}

extension View {
    /// Pull-to-refresh exists on iOS only; elsewhere the modifier is a no-op.
    @ViewBuilder
    func refreshableOnIOS(_ action: @escaping @Sendable () async -> Void) -> some View {
        #if os(iOS)
            refreshable(action: action)
        #else
            self
        #endif
    }
}

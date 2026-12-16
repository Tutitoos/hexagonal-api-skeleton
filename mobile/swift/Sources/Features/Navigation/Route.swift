import Foundation

/// Screens pushed on top of the list, which is the root and never appears here.
public enum Route: Hashable, Sendable {
    case todo(UUID)
    case login
}

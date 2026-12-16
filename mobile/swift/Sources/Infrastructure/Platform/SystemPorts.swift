import Core
import Foundation

/// shortcut: the device clock stamps creation and completion with no skew correction, so a wrong clock orders todos wrongly, take server-assigned times once the server orders todos.
public struct SystemClock: Clock {
    public init() {}

    public func now() -> Date {
        Date()
    }
}

public struct UUIDGenerator: IDGenerator {
    public init() {}

    public func next() -> UUID {
        UUID()
    }
}

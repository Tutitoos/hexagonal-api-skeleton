import Core
import Foundation

public let fixtureEpoch = Date(timeIntervalSince1970: 1_800_000_000)

/// A UUID whose value is `n`, so tests can name todos by number.
public func fixedUUID(_ n: Int) -> UUID {
    UUID(
        uuid: (
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            UInt8(truncatingIfNeeded: n >> 24), UInt8(truncatingIfNeeded: n >> 16),
            UInt8(truncatingIfNeeded: n >> 8), UInt8(truncatingIfNeeded: n)
        ))
}

/// A todo created `minutes` after the fixture epoch; a completed one finishes one second later.
public func makeTodo(
    _ n: Int, title: String = "Task", minutes: Int = 0, completed: Bool = false
) throws -> Todo {
    let created = fixtureEpoch.addingTimeInterval(TimeInterval(minutes * 60))
    let state: Todo.State = completed ? .completed(at: created.addingTimeInterval(1)) : .open
    return try Todo(id: fixedUUID(n), title: title, createdAt: created, state: state)
}

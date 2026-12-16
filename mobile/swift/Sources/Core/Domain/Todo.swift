import Foundation

/// A task the user keeps. Identity and time are passed in by the caller, never read from the system.
public struct Todo: Sendable, Equatable, Identifiable {
    public enum State: Sendable, Equatable {
        case open
        case completed(at: Date)
    }

    public static let maxTitleScalars = 200

    public let id: UUID
    public let title: String
    public let createdAt: Date
    public private(set) var state: State

    public init(id: UUID, title: String, createdAt: Date, state: State = .open) throws(DomainError)
    {
        self.id = id
        self.title = try Self.validatedTitle(title)
        self.createdAt = createdAt
        self.state = state
    }

    public var isCompleted: Bool {
        if case .completed = state { return true }
        return false
    }

    /// Idempotent: a completed todo keeps the time it was first completed.
    public mutating func complete(at date: Date) {
        guard !isCompleted else { return }
        state = .completed(at: date)
    }

    /// Completion only moves forward: completed wins, and the earliest completion time is kept.
    mutating func absorbCompletion(_ other: State) {
        switch (state, other) {
        case (.completed(let mine), .completed(let theirs)):
            state = .completed(at: min(mine, theirs))
        case (.open, .completed): state = other
        default: break
        }
    }

    private static func validatedTitle(_ raw: String) throws(DomainError) -> String {
        let title = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !title.isEmpty, title.unicodeScalars.count <= maxTitleScalars else {
            throw .invalidTitle
        }
        let hasHiddenScalar = title.unicodeScalars.contains { scalar in
            switch scalar.properties.generalCategory {
            case .control, .format, .lineSeparator, .paragraphSeparator: true
            default: false
            }
        }
        guard !hasHiddenScalar else { throw .invalidTitle }
        return title
    }
}

public enum TodoLimits {
    /// Upper bound on stored todos; keeps the local file and each sync payload bounded.
    public static let maxCount = 5_000
}

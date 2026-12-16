import Core
import Foundation

/// Local todos in one versioned JSON file. Writes are atomic and protected until first unlock. A file it
/// cannot read is refused and left untouched, so a bad write never erases data silently.
/// shortcut: the whole list lives in one JSON file rewritten on every change and read under an 8 MiB bound, move to SQLite or SwiftData before the list nears that bound.
public actor FileTodoStore: TodoStore {
    public static let maxFileBytes = 8 * 1024 * 1024
    public static let schemaVersion = 1

    private struct StoredFile: Codable {
        let version: Int
        let todos: [TodoRecord]
    }

    private let fileURL: URL

    public init(fileURL: URL) {
        self.fileURL = fileURL
    }

    public func all() throws(DomainError) -> [Todo] {
        try load()
    }

    public func update(_ change: @Sendable ([Todo]) throws(DomainError) -> [Todo])
        throws(DomainError)
    {
        // No suspension point between load and save: the actor runs this whole body without interleaving.
        let next = try change(try load())
        guard next.count <= TodoLimits.maxCount else { throw .tooManyTodos }
        try save(next)
    }

    private func load() throws(DomainError) -> [Todo] {
        guard FileManager.default.fileExists(atPath: fileURL.path) else { return [] }
        guard let size = try? fileURL.resourceValues(forKeys: [.fileSizeKey]).fileSize,
            size <= Self.maxFileBytes
        else {
            AppLog.storage.error("todo file is unreadable or larger than the bound")
            throw .storageCorrupt
        }
        let data: Data
        do {
            data = try Data(contentsOf: fileURL)
        } catch {
            throw .storageUnavailable
        }
        let stored: StoredFile
        do {
            stored = try JSONDecoder().decode(StoredFile.self, from: data)
        } catch {
            AppLog.storage.error("todo file is not valid JSON")
            throw .storageCorrupt
        }
        guard stored.version == Self.schemaVersion else { throw .storageVersionUnsupported }
        return try stored.todos.map { record throws(DomainError) -> Todo in
            do {
                return try record.domain()
            } catch {
                AppLog.storage.error("todo file holds an invalid todo")
                throw .storageCorrupt
            }
        }
    }

    private func save(_ todos: [Todo]) throws(DomainError) {
        guard
            let data = try? JSONEncoder().encode(
                StoredFile(
                    version: Self.schemaVersion,
                    todos: todos.map(TodoRecord.init)
                ))
        else {
            throw .unexpected
        }
        do {
            try FileManager.default.createDirectory(
                at: fileURL.deletingLastPathComponent(), withIntermediateDirectories: true
            )
            try data.write(
                to: fileURL,
                options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        } catch {
            AppLog.storage.error("todo file write failed")
            throw .storageUnavailable
        }
    }
}

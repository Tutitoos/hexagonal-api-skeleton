import Core
import Foundation
import TestSupport
import Testing

@testable import Infrastructure

@Suite struct FileTodoStoreTests {
    /// A fresh directory per test; the caller removes it with `cleanUp`.
    private func scratchFile() throws -> URL {
        let directory = FileManager.default.temporaryDirectory
            .appending(path: "tasks-tests-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory.appending(path: "todos.json")
    }

    private func cleanUp(_ file: URL) {
        try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
    }

    @Test func aMissingFileReadsAsAnEmptyList() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }

        #expect(try await FileTodoStore(fileURL: file).all().isEmpty)
    }

    @Test func updatesSurviveReopeningTheStore() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }
        let open = try makeTodo(1, title: "Buy milk", minutes: 2)
        let done = try makeTodo(2, title: "Ship", minutes: 1, completed: true)
        let fractional = try Todo(
            id: fixedUUID(3), title: "Sub-second", createdAt: fixtureEpoch.addingTimeInterval(0.125)
        )

        try await FileTodoStore(fileURL: file).update { _ in [open, done, fractional] }

        #expect(try await FileTodoStore(fileURL: file).all() == [open, done, fractional])
    }

    @Test func aWriteLeavesOnlyTheTodoFileBehind() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }

        let todo = try makeTodo(1)
        try await FileTodoStore(fileURL: file).update { _ in [todo] }

        let entries = try FileManager.default.contentsOfDirectory(
            atPath: file.deletingLastPathComponent().path)
        #expect(entries == ["todos.json"])
    }

    @Test func aCorruptFileIsRefusedAndNeverOverwritten() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }
        let garbage = Data("{not json".utf8)
        try garbage.write(to: file)
        let store = FileTodoStore(fileURL: file)

        await #expect(throws: DomainError.storageCorrupt) {
            _ = try await store.all()
        }
        await #expect(throws: DomainError.storageCorrupt) {
            try await store.update { $0 }
        }
        #expect(try Data(contentsOf: file) == garbage)
    }

    @Test func aFileWithAnotherSchemaVersionIsRefusedAndNeverOverwritten() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }
        let future = Data(#"{"version":2,"todos":[]}"#.utf8)
        try future.write(to: file)
        let store = FileTodoStore(fileURL: file)

        await #expect(throws: DomainError.storageVersionUnsupported) {
            _ = try await store.all()
        }
        await #expect(throws: DomainError.storageVersionUnsupported) {
            try await store.update { $0 }
        }
        #expect(try Data(contentsOf: file) == future)
    }

    @Test func aStoredTodoWithAnInvalidTitleMakesTheFileCorrupt() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }
        try Data(
            #"{"version":1,"todos":[{"id":"00000000-0000-0000-0000-000000000001","title":"  ","createdAt":1}]}"#
                .utf8
        )
        .write(to: file)

        await #expect(throws: DomainError.storageCorrupt) {
            _ = try await FileTodoStore(fileURL: file).all()
        }
    }

    @Test func aFileLargerThanTheBoundIsRefusedBeforeItIsRead() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }
        try Data(repeating: 0x20, count: FileTodoStore.maxFileBytes + 1).write(to: file)

        await #expect(throws: DomainError.storageCorrupt) {
            _ = try await FileTodoStore(fileURL: file).all()
        }
    }

    @Test func refusesToStoreMoreTodosThanTheLimitAndWritesNothing() async throws {
        let file = try scratchFile()
        defer { cleanUp(file) }
        let todos = try (1...(TodoLimits.maxCount + 1)).map { try makeTodo($0) }

        await #expect(throws: DomainError.tooManyTodos) {
            try await FileTodoStore(fileURL: file).update { _ in todos }
        }
        #expect(!FileManager.default.fileExists(atPath: file.path))
    }

    // shortcut: this iOS-only assertion never runs in make verify, which has no simulator test scheme, run it from an Xcode test action on an iOS destination once one exists.
    #if os(iOS)
        @Test func writesAreProtectedUntilTheFirstUnlock() async throws {
            let file = try scratchFile()
            defer { cleanUp(file) }

            let todo = try makeTodo(1)
            try await FileTodoStore(fileURL: file).update { _ in [todo] }

            let attributes = try FileManager.default.attributesOfItem(atPath: file.path)
            #expect(
                attributes[.protectionKey] as? FileProtectionType
                    == .completeUntilFirstUserAuthentication)
        }
    #endif
}

import Core
import Foundation
import TestSupport
import Testing

@Suite struct TodoMergeTests {
    @Test func unionsByIdKeepingTheLocalTitleAndCreationTime() throws {
        let local = try makeTodo(1, title: "Local title", minutes: 1)
        let remoteSame = try makeTodo(1, title: "Remote title", minutes: 9)
        let remoteNew = try makeTodo(2, title: "From server", minutes: 2)

        let merged = TodoMerge.merge(local: [local], remote: [remoteSame, remoteNew])

        #expect(merged == [local, remoteNew])
    }

    @Test(arguments: [
        (localCompleted: false, remoteCompleted: true, expectedCompleted: true),
        (localCompleted: true, remoteCompleted: false, expectedCompleted: true),
        (localCompleted: false, remoteCompleted: false, expectedCompleted: false),
    ])
    func completionOnlyMovesForward(
        localCompleted: Bool, remoteCompleted: Bool, expectedCompleted: Bool
    ) throws {
        let local = try makeTodo(1, completed: localCompleted)
        let remote = try makeTodo(1, completed: remoteCompleted)

        let merged = TodoMerge.merge(local: [local], remote: [remote])

        #expect(merged.first?.isCompleted == expectedCompleted)
    }

    @Test func keepsTheEarliestCompletionWhenBothSidesCompleted() throws {
        let local = try makeTodo(1, minutes: 0, completed: true)
        let later = try Todo(
            id: fixedUUID(1), title: "Task", createdAt: fixtureEpoch,
            state: .completed(at: fixtureEpoch.addingTimeInterval(500))
        )

        let merged = TodoMerge.merge(local: [later], remote: [local])

        #expect(merged.first?.state == local.state)
    }

    @Test func mergingTheSameSnapshotTwiceChangesNothing() throws {
        let local = [try makeTodo(1, minutes: 3), try makeTodo(2, minutes: 1, completed: true)]
        let remote = [try makeTodo(2, minutes: 1), try makeTodo(3, minutes: 2, completed: true)]

        let once = TodoMerge.merge(local: local, remote: remote)
        let twice = TodoMerge.merge(local: once, remote: remote)

        #expect(twice == once)
    }

    @Test func ordersByCreationTimeThenIdForAStableResult() throws {
        let late = try makeTodo(1, minutes: 5)
        let early = try makeTodo(2, minutes: 1)
        let tie = try makeTodo(3, minutes: 1)

        let merged = TodoMerge.merge(local: [late, tie], remote: [early])

        #expect(merged.map(\.id) == [early.id, tie.id, late.id])
    }
}

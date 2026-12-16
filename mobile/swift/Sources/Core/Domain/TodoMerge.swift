import Foundation

/// Union of two snapshots by id. Local titles and creation times win; completion only moves forward.
/// Idempotent: merging the same remote snapshot twice changes nothing, so sync can be retried safely.
/// shortcut: no todo can be deleted, so a plain union is safe, add tombstones before the first delete ships or a deleted todo returns on the next sync.
/// shortcut: titles never change after creation, so local-wins never chooses between two edits, add per-field versions before title editing ships.
public enum TodoMerge {
    public static func merge(local: [Todo], remote: [Todo]) -> [Todo] {
        var byID: [UUID: Todo] = [:]
        for todo in local {
            byID[todo.id] = todo
        }
        for incoming in remote {
            if var existing = byID[incoming.id] {
                existing.absorbCompletion(incoming.state)
                byID[incoming.id] = existing
            } else {
                byID[incoming.id] = incoming
            }
        }
        return byID.values.sorted { lhs, rhs in
            if lhs.createdAt != rhs.createdAt { return lhs.createdAt < rhs.createdAt }
            return lhs.id.uuidString < rhs.id.uuidString
        }
    }
}

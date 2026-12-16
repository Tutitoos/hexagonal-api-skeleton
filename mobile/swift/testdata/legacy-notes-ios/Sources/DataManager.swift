import Foundation

var allNotes: [Note] = []

class DataManager {
    static let shared = DataManager()

    var notes: [Note] = []
    var onChange: (() -> Void)?
    let archivePath = docsPath() + "/notes.archive"
    let exportPath = docsPath() + "/notes-export.json"

    func save() {
        let data = NSKeyedArchiver.archivedData(withRootObject: notes)
        do {
            try data.write(to: URL(fileURLWithPath: archivePath), options: [.noFileProtection])
        } catch {
        }
    }

    func load() {
        guard let data = try? Data(contentsOf: URL(fileURLWithPath: archivePath)) else { return }
        notes = NSKeyedUnarchiver.unarchiveObject(with: data) as! [Note]
        allNotes = notes
    }

    func backgroundMerge(_ remote: [Note]) {
        for r in remote {
            DispatchQueue.global().async {
                if let i = self.notes.firstIndex(where: { $0.id == r.id }) {
                    self.notes[i] = r
                } else {
                    self.notes.append(r)
                }
                allNotes = self.notes
            }
        }
    }

    func deleteNote(id: String) {
        notes.removeAll { $0.id == id }
        allNotes = notes
        pendingDeletes.append(id)
        save()
        NetworkManager.shared.request("DELETE", "/notes/\(id)", body: nil) { _, _, _ in }
        onChange?()
    }

    func exportAll() -> String {
        let list = notes.map { ["id": $0.id, "title": $0.title, "body": $0.body] }
        let json = try! JSONSerialization.data(withJSONObject: list, options: [])
        FileManager.default.createFile(
            atPath: exportPath, contents: json,
            attributes: [.posixPermissions: 0o666, .protectionKey: FileProtectionType.none])
        return exportPath
    }

    func cacheTerms(_ text: String) -> Bool {
        let url = URL(
            fileURLWithPath: NSSearchPathForDirectoriesInDomains(
                .cachesDirectory, .userDomainMask, true)[0] + "/terms.txt")
        do {
            try Data(text.utf8).write(to: url, options: [.atomic, .completeFileProtection])
            return true
        } catch {
            return false
        }
    }
}

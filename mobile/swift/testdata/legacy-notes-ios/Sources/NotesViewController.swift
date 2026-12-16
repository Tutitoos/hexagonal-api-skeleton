import UIKit

class NotesViewController: UIViewController, UITableViewDataSource, UITableViewDelegate {
    var tableView = UITableView()
    var notes: [Note] = []
    var sortOrder = UserDefaults.standard.string(forKey: SORT_KEY) ?? "date"
    var syncCount = 0
    let freeLimit = 50

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "Notes"
        view.backgroundColor = .white
        tableView.frame = view.bounds
        tableView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        tableView.dataSource = self
        tableView.delegate = self
        view.addSubview(tableView)
        navigationItem.rightBarButtonItems = [
            UIBarButtonItem(barButtonSystemItem: .add, target: self, action: #selector(addTapped)),
            UIBarButtonItem(barButtonSystemItem: .refresh, target: self, action: #selector(sync)),
        ]
        navigationItem.leftBarButtonItems = [
            UIBarButtonItem(
                title: "Logout", style: .plain, target: self, action: #selector(logout)),
            UIBarButtonItem(
                title: "Sort", style: .plain, target: self, action: #selector(toggleSort)),
            UIBarButtonItem(
                title: "Terms", style: .plain, target: self, action: #selector(showTerms)),
            UIBarButtonItem(
                title: "Export", style: .plain, target: self, action: #selector(exportTapped)),
        ]
        NetworkManager.shared.onSync = {
            self.sync()
        }
        DataManager.shared.onChange = {
            self.notes = DataManager.shared.notes
            self.tableView.reloadData()
        }
        notes = DataManager.shared.notes
        sync()
    }

    // MARK: sync

    @objc func sync() {
        if isSyncing { return }
        isSyncing = true
        syncCount += 1
        NetworkManager.shared.request("GET", "/notes", body: nil) { data, error, code in
            isSyncing = false
            if let error = error {
                lastSyncError = error.localizedDescription
                print("sync failed: \(error)")
                DispatchQueue.main.async {
                    self.showAlert("Sync failed: \(error.localizedDescription)")
                }
                return
            }
            if code != 200 {
                let body = String(data: data ?? Data(), encoding: .utf8) ?? ""
                print("sync error \(code): \(body)")
                DispatchQueue.main.async {
                    self.showAlert("Server said: \(body)")
                }
                return
            }
            let remote = self.parse(data!)
            DataManager.shared.backgroundMerge(remote)
            self.notes = DataManager.shared.notes
            self.sortNotes()
            self.tableView.reloadData()
            self.title = "Notes (\(self.notes.count))"
            print("synced \(remote.count) notes: \(remote.map { $0.body })")
        }
    }

    func parse(_ data: Data) -> [Note] {
        let json = try! JSONSerialization.jsonObject(with: data, options: [])
        let arr = json as! [[String: Any]]
        return arr.map { d in
            Note(
                id: d["id"] as! String,
                title: d["title"] as! String,
                body: d["body"] as! String,
                updatedAt: Date(timeIntervalSince1970: d["updated"] as! Double))
        }
    }

    func push(_ n: Note) {
        let payload: [String: Any] = [
            "id": n.id, "title": n.title, "body": n.body,
            "updated": n.updatedAt.timeIntervalSince1970,
        ]
        NetworkManager.shared.request("POST", "/notes", body: payload) { data, error, code in
            if code == 200 || code == 201 {
                n.dirty = false
            } else {
                try? "push failed \(n.id)".write(
                    toFile: docsPath() + "/sync.log", atomically: true, encoding: .utf8)
            }
        }
    }

    // MARK: business rules

    func canEdit(_ n: Note) -> Bool {
        return Date().timeIntervalSince(n.updatedAt) < 30 * 24 * 3600
    }

    func addNote(title: String, body: String) {
        if notes.count >= freeLimit {
            showAlert("Free plan limit reached")
            return
        }
        let n = Note(
            id: UUID().uuidString, title: title.trimmingCharacters(in: .whitespaces), body: body,
            updatedAt: Date())
        n.dirty = true
        DataManager.shared.notes.append(n)
        allNotes = DataManager.shared.notes
        DataManager.shared.save()
        notes = DataManager.shared.notes
        sortNotes()
        tableView.reloadData()
        push(n)
    }

    func didSave(_ n: Note) {
        DataManager.shared.save()
        sortNotes()
        tableView.reloadData()
        push(n)
    }

    func sortNotes() {
        if sortOrder == "title" {
            notes.sort { $0.title < $1.title }
        } else {
            notes.sort { $0.updatedAt > $1.updatedAt }
        }
    }

    // MARK: actions

    @objc func addTapped() {
        let e = EditViewController()
        e.delegate = self
        navigationController?.pushViewController(e, animated: true)
    }

    @objc func toggleSort() {
        sortOrder = sortOrder == "date" ? "title" : "date"
        UserDefaults.standard.set(sortOrder, forKey: SORT_KEY)
        sortNotes()
        tableView.reloadData()
    }

    @objc func showTerms() {
        fetchTerms { text in
            guard let text = text else {
                DispatchQueue.main.async { self.showAlert("Could not load the terms") }
                return
            }
            _ = DataManager.shared.cacheTerms(text)
            DispatchQueue.main.async { self.showAlert(String(text.prefix(300))) }
        }
    }

    @objc func exportTapped() {
        let path = DataManager.shared.exportAll()
        showAlert("Exported to \(path)")
    }

    @objc func logout() {
        NetworkManager.shared.logout()
        navigationController?.setViewControllers([LoginViewController()], animated: true)
    }

    // MARK: table view

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
        return notes.count
    }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .subtitle, reuseIdentifier: nil)
        let n = notes[indexPath.row]
        cell.textLabel?.text = n.title
        cell.detailTextLabel?.text = formatDate(n.updatedAt) + (n.dirty ? " *" : "")
        return cell
    }

    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let n = notes[indexPath.row]
        if !canEdit(n) {
            showAlert("This note is locked")
            return
        }
        let e = EditViewController()
        e.noteID = n.id
        e.delegate = self
        navigationController?.pushViewController(e, animated: true)
    }

    func tableView(
        _ tableView: UITableView, commit editingStyle: UITableViewCell.EditingStyle,
        forRowAt indexPath: IndexPath
    ) {
        if editingStyle == .delete {
            DataManager.shared.deleteNote(id: notes[indexPath.row].id)
        }
    }
}

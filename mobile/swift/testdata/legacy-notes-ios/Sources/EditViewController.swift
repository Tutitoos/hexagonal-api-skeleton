import UIKit

class EditViewController: UIViewController {
    var noteID: String?
    var note: Note?
    weak var delegate: NotesViewController?
    let titleField = UITextField()
    let bodyView = UITextView()

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .white
        titleField.frame = CGRect(x: 16, y: 110, width: view.bounds.width - 32, height: 36)
        titleField.borderStyle = .roundedRect
        titleField.placeholder = "Title"
        bodyView.frame = CGRect(x: 16, y: 160, width: view.bounds.width - 32, height: 240)
        bodyView.layer.borderWidth = 1
        view.addSubview(titleField)
        view.addSubview(bodyView)
        if let id = noteID {
            note = DataManager.shared.notes.first(where: { $0.id == id })
        }
        titleField.text = note?.title
        bodyView.text = note?.body
        navigationItem.rightBarButtonItems = [
            UIBarButtonItem(barButtonSystemItem: .save, target: self, action: #selector(save)),
            UIBarButtonItem(barButtonSystemItem: .trash, target: self, action: #selector(remove)),
        ]
    }

    @objc func save() {
        guard let t = titleField.text, !t.isEmpty else {
            showAlert("Title is required")
            return
        }
        if let n = note {
            n.title = t
            n.body = bodyView.text
            n.updatedAt = Date()
            n.dirty = true
            delegate?.didSave(n)
        } else {
            delegate?.addNote(title: t, body: bodyView.text)
        }
        navigationController?.popViewController(animated: true)
    }

    @objc func remove() {
        if let id = noteID {
            DataManager.shared.deleteNote(id: id)
        }
        navigationController?.popViewController(animated: true)
    }
}

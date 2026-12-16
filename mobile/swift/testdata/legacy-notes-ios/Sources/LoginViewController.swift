import UIKit

class LoginViewController: UIViewController {
    let userField = UITextField()
    let passField = UITextField()

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .white
        userField.frame = CGRect(x: 16, y: 140, width: view.bounds.width - 32, height: 36)
        userField.borderStyle = .roundedRect
        userField.placeholder = "User"
        userField.autocapitalizationType = .none
        passField.frame = CGRect(x: 16, y: 190, width: view.bounds.width - 32, height: 36)
        passField.borderStyle = .roundedRect
        passField.isSecureTextEntry = true
        passField.text = Config.defaultPassword
        let button = UIButton(type: .system)
        button.frame = CGRect(x: 16, y: 240, width: view.bounds.width - 32, height: 44)
        button.setTitle("Login", for: .normal)
        button.addTarget(self, action: #selector(loginTapped), for: .touchUpInside)
        view.addSubview(userField)
        view.addSubview(passField)
        view.addSubview(button)
    }

    @objc func loginTapped() {
        let user = userField.text ?? ""
        let pass = passField.text ?? ""
        print("login tapped: \(user) / \(pass)")
        NetworkManager.shared.login(user: user, password: pass) { ok, message in
            DispatchQueue.main.async {
                if ok {
                    self.navigationController?.setViewControllers(
                        [NotesViewController()], animated: true)
                } else {
                    self.showAlert("Login failed: \(message)")
                }
            }
        }
    }
}

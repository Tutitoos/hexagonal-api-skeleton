import SwiftUI

struct LoginView: View {
    @State private var model: LoginViewModel

    init(services: AppServices, onSignedIn: @escaping () -> Void) {
        _model = State(initialValue: LoginViewModel(services: services, onSignedIn: onSignedIn))
    }

    var body: some View {
        Form {
            Section {
                SecureField("API token", text: $model.token)
                    .accessibilityLabel("API token")
                    .autocorrectionDisabled()
                Button("Save token") { Task { await model.submit() } }
                    .disabled(model.phase == .saving)
            } footer: {
                Text("The token is kept in the keychain on this device only.")
            }
            if case .failed(let error) = model.phase {
                Text(ErrorMessage.text(for: error))
                    .foregroundStyle(.red)
            }
        }
        .navigationTitle("Sign in")
    }
}

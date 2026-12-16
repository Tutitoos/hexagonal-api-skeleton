import SwiftUI

/// Shown instead of the app when the build cannot run securely. The app never runs unconfigured.
public struct ConfigurationErrorView: View {
    private let message: String

    public init(message: String) {
        self.message = message
    }

    public var body: some View {
        ContentUnavailableView {
            Label("Not configured", systemImage: "exclamationmark.triangle")
        } description: {
            Text(message)
        }
    }
}

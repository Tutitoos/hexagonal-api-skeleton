import Features
import SwiftUI

@main
struct TasksApp: App {
    private let launch = Composition.launch()

    var body: some Scene {
        WindowGroup {
            switch launch {
            case .ready(let model):
                RootView(model: model)
            case .misconfigured(let message):
                ConfigurationErrorView(message: message)
            }
        }
    }
}

import Core
import SwiftUI

struct TodoListView: View {
    @State private var model: TodoListViewModel
    private let onSignIn: () -> Void

    init(services: AppServices, onSignIn: @escaping () -> Void) {
        _model = State(initialValue: TodoListViewModel(services: services))
        self.onSignIn = onSignIn
    }

    var body: some View {
        List {
            Section {
                HStack {
                    TextField("New task", text: $model.draftTitle)
                        .accessibilityLabel("New task title")
                        .autocorrectionDisabled()
                        .onSubmit { Task { await model.addDraft() } }
                    Button("Add") { Task { await model.addDraft() } }
                        .accessibilityLabel("Add task")
                }
                statusMessage
            }
            Section {
                ForEach(model.items) { item in
                    NavigationLink(value: Route.todo(item.id)) {
                        TodoRow(item: item)
                    }
                    .swipeActions {
                        if !item.isCompleted {
                            Button("Complete") { Task { await model.complete(item.id) } }
                                .tint(.green)
                        }
                    }
                }
            }
        }
        .navigationTitle("Tasks")
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button("Sync") { Task { await model.sync() } }
                    .accessibilityLabel("Sync with server")
            }
            ToolbarItem {
                Button("Sign out") { Task { await model.signOut() } }
            }
        }
        .refreshableOnIOS { await model.sync() }
        .task { await model.reload() }
    }

    @ViewBuilder
    private var statusMessage: some View {
        switch model.phase {
        case .idle:
            EmptyView()
        case .syncing:
            ProgressView("Syncing")
        case .needsSignIn:
            Button("Sign in to sync", action: onSignIn)
        case .failed(let error):
            Text(ErrorMessage.text(for: error))
                .foregroundStyle(.red)
        }
    }
}

private struct TodoRow: View {
    let item: TodoSummary

    var body: some View {
        Label {
            Text(item.title)
                .strikethrough(item.isCompleted)
                .foregroundStyle(item.isCompleted ? .secondary : .primary)
        } icon: {
            Image(systemName: item.isCompleted ? "checkmark.circle.fill" : "circle")
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(item.title), \(item.isCompleted ? "completed" : "open")")
    }
}

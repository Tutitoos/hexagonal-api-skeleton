import Core
import SwiftUI

struct TodoDetailView: View {
    @State private var model: TodoDetailViewModel

    init(id: UUID, services: AppServices) {
        _model = State(initialValue: TodoDetailViewModel(id: id, services: services))
    }

    var body: some View {
        Group {
            switch model.state {
            case .loading:
                ProgressView()
            case .loaded(let item):
                detail(for: item)
            case .notFound:
                ContentUnavailableView("Task not found", systemImage: "questionmark.circle")
            case .failed(let error):
                ContentUnavailableView(
                    "Could not open the task",
                    systemImage: "exclamationmark.triangle",
                    description: Text(ErrorMessage.text(for: error))
                )
            }
        }
        .navigationTitle("Task")
        .task { await model.load() }
    }

    private func detail(for item: TodoSummary) -> some View {
        Form {
            LabeledContent("Title", value: item.title)
            LabeledContent(
                "Created", value: item.createdAt.formatted(date: .abbreviated, time: .shortened))
            Section {
                if item.isCompleted {
                    Label("Completed", systemImage: "checkmark.circle.fill")
                } else {
                    Button("Mark as completed") { Task { await model.complete() } }
                        .accessibilityLabel("Mark \(item.title) as completed")
                }
            }
        }
    }
}

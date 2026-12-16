import os

/// Loggers for the adapters. Interpolations stay private unless they are codes or counts.
/// Tokens, titles, URLs and response bodies are never logged.
enum AppLog {
    static let subsystem = "com.example.tasks"
    static let sync = Logger(subsystem: subsystem, category: "sync")
    static let storage = Logger(subsystem: subsystem, category: "storage")
}

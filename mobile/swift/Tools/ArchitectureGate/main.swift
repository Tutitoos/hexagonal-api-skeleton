import Foundation

// Usage: swift run ArchitectureGate [package-root]
// Exit codes: 0 clean, 1 violations, 2 the tree could not be read or is incomplete.

let root = URL(
    fileURLWithPath: CommandLine.arguments.dropFirst().first
        ?? FileManager.default.currentDirectoryPath)

do {
    let files = try SourceTree.load(root: root)
    let violations = try ArchitectureRules.scan(files)
    for violation in violations {
        print("\(violation.path):\(violation.line) [\(violation.rule)] \(violation.message)")
    }
    if violations.isEmpty {
        print("architecture gate: \(files.count) files, no violations")
        exit(0)
    }
    print("architecture gate: \(violations.count) violation(s) in \(files.count) files")
    exit(1)
} catch {
    print("architecture gate: \(error)")
    exit(2)
}

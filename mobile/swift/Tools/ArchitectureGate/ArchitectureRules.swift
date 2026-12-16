import Foundation

/// One finding: where it is, which rule fired, and what to do instead.
public struct Violation: Sendable, Equatable {
    public let path: String
    public let line: Int
    public let rule: String
    public let message: String
}

/// A file the gate reads. `path` is relative to the package root, with forward slashes.
public struct SourceFile: Sendable, Equatable {
    public let path: String
    public let text: String

    public init(path: String, text: String) {
        self.path = path
        self.text = text
    }
}

/// Every rule is a regex over one view of the file. Each rule is exercised by a planted violation in
/// ArchitectureGateTests, and a meta-test fails if a rule has no planted case.
enum ArchitectureRules {
    static let knownModules: Set<String> = ["Core", "Infrastructure", "Features"]
    static let configExtensions: Set<String> = [
        "plist", "yml", "yaml", "xcconfig", "json", "entitlements",
    ]
    static let compositionRoot = "App/Composition.swift"

    static let all: [Rule] = [
        Rule(
            id: "core-imports", scope: .core, text: .code,
            pattern: importLine(module: "(?!Foundation(?![A-Za-z0-9_]))[A-Za-z_][A-Za-z0-9_]*"),
            message: "Core may import only Foundation; ports and values stay free of frameworks"
        ),
        Rule(
            id: "features-no-infrastructure", scope: .features, text: .code,
            pattern: importLine(module: "Infrastructure"),
            message:
                "Features depend on Core use cases and ports only; the composition root wires adapters"
        ),
        Rule(
            id: "infrastructure-no-features", scope: .infrastructure, text: .code,
            pattern: importLine(module: "Features"),
            message: "Infrastructure implements Core ports and never reaches into presentation"
        ),
        Rule(
            id: "uikit-confined", scope: .sources, text: .code,
            pattern: importLine(module: "UIKit"),
            message: "UIKit belongs to the App target only; features use SwiftUI"
        ),
        Rule(
            id: "core-no-clock", scope: .core, text: .code,
            pattern:
                "(?:^|[^\\w.])Date\\s*\\(\\s*\\)|(?:^|[^A-Za-z0-9_])Date\\.now(?![A-Za-z0-9_])",
            message: "Core receives time through the Clock port, never from Date()"
        ),
        Rule(
            id: "core-no-random", scope: .core, text: .code,
            pattern:
                "(?:^|[^\\w.])UUID\\s*\\(\\s*\\)|\\.random(?![A-Za-z0-9_])|\\.randomElement\\s*\\(|SystemRandomNumberGenerator",
            message:
                "Core receives identifiers through the IDGenerator port, never from UUID() or random sources"
        ),
        Rule(
            id: "no-dispatch-queue", scope: .swiftAll, text: .code,
            pattern: "(?:^|[^A-Za-z0-9_])Dispatch(?:Queue|Semaphore|Group)(?![A-Za-z0-9_])",
            message:
                "use structured concurrency (actors, async let, task groups) instead of Dispatch"
        ),
        Rule(
            id: "no-print", scope: .swiftAll, text: .code,
            pattern: "(?:^|[^\\w.])(?:print|debugPrint|NSLog)\\s*\\(",
            message:
                "log through os.Logger with privacy annotations; print and NSLog are not allowed"
        ),
        Rule(
            id: "no-try-bang", scope: .swiftAll, text: .code,
            pattern: "(?:^|[^A-Za-z0-9_])try!",
            message: "handle the error: throw it, or use a typed failure the caller can act on"
        ),
        Rule(
            id: "no-as-bang", scope: .swiftAll, text: .code,
            pattern: "(?:^|[^A-Za-z0-9_])as!",
            message: "use a conditional cast and handle the failure"
        ),
        Rule(
            id: "no-arbitrary-loads", scope: .config, text: .raw,
            pattern: "NSAllowsArbitraryLoads",
            message: "App Transport Security stays on; the API must be reached over https"
        ),
        Rule(
            id: "no-userdefaults", scope: .swiftAll, text: .code,
            pattern: "(?:^|[^A-Za-z0-9_])UserDefaults(?![A-Za-z0-9_])",
            message:
                "UserDefaults is not allowed for credentials or state; add `// justified: <non-sensitive preference>` on this line or the line above for a real UI preference",
            exemptMarker: "// justified:"
        ),
        Rule(
            id: "unchecked-needs-justification", scope: .swiftAll, text: .code,
            pattern: "@unchecked\\s+Sendable|nonisolated\\s*\\(\\s*unsafe\\s*\\)",
            message:
                "add a `// justified: <why this is safe>` comment on this line or the line above",
            exemptMarker: "// justified:"
        ),
        Rule(
            id: "no-task-detached", scope: .swiftAll, text: .code,
            pattern: "(?:^|[^A-Za-z0-9_])Task\\s*\\.\\s*detached(?![A-Za-z0-9_])",
            message:
                "Task.detached drops actor, priority and task-local context; use Task or a task group"
        ),
        Rule(
            id: "no-http-literal", scope: .sources, text: .codeAndStrings,
            pattern: "http://",
            message:
                "cleartext URLs are not allowed in sources; the base URL comes from configuration"
        ),
        Rule(
            id: "no-junk-file-names", scope: .swiftAll, text: .path,
            pattern: "/(utils|helpers|common|manager|managers|misc)\\.swift$",
            message: "name the file after what it contains; catch-all names hide responsibilities"
        ),
        Rule(
            id: "composition-root-only", scope: .appOutsideComposition, text: .code,
            pattern: importLine(module: "Infrastructure"),
            message:
                "only App/Composition.swift wires adapters; other app files must not import Infrastructure"
        ),
        Rule(
            id: "config-in-composition-root", scope: .appOutsideComposition, text: .code,
            pattern: "(?:^|[^A-Za-z0-9_])Bundle\\s*\\.\\s*main(?![A-Za-z0-9_])",
            message: "read build configuration only in App/Composition.swift"
        ),
        Rule(
            id: "layout", scope: .unknownSources, text: .path,
            pattern: ".",
            message: "Sources/ holds only the Core, Infrastructure and Features modules"
        ),
    ]

    /// Matches an `import` line whose module matches `module`, allowing attributes and kind keywords.
    static func importLine(module: String) -> String {
        "^\\s*(?:@\\w+\\s+|public\\s+|internal\\s+|package\\s+|private\\s+|fileprivate\\s+)*"
            + "import\\s+(?:(?:struct|class|enum|protocol|typealias|func|var|let)\\s+)?"
            + module + "(?![A-Za-z0-9_])"
    }

    /// Runs every rule over the files in its scope. Patterns compile once per scan.
    static func scan(_ files: [SourceFile]) throws -> [Violation] {
        var found: [Violation] = []
        for rule in all {
            let regex = try Regex(rule.pattern)
            for file in files where rule.scope.contains(file.path) {
                found += try violations(of: rule, matching: regex, in: file)
            }
        }
        return found.sorted { lhs, rhs in
            if lhs.path != rhs.path { return lhs.path < rhs.path }
            if lhs.line != rhs.line { return lhs.line < rhs.line }
            return lhs.rule < rhs.rule
        }
    }

    private static func violations(
        of rule: Rule, matching regex: Regex<AnyRegexOutput>, in file: SourceFile
    ) throws -> [Violation] {
        if rule.text == .path {
            guard file.path.contains(regex) else { return [] }
            return [Violation(path: file.path, line: 1, rule: rule.id, message: rule.message)]
        }
        let source =
            switch rule.text {
            case .raw: file.text
            case .code: SourceLexer.code(file.text)
            case .codeAndStrings: SourceLexer.codeAndStrings(file.text)
            case .path: file.text
            }
        let lines = source.split(separator: "\n", omittingEmptySubsequences: false)
        let rawLines = file.text.split(separator: "\n", omittingEmptySubsequences: false)
        var out: [Violation] = []
        for (index, line) in lines.enumerated() where line.contains(regex) {
            if let marker = rule.exemptMarker {
                let justified =
                    rawLines[index].contains(marker)
                    || (index > 0 && rawLines[index - 1].contains(marker))
                if justified { continue }
            }
            out.append(
                Violation(path: file.path, line: index + 1, rule: rule.id, message: rule.message))
        }
        return out
    }
}

struct Rule: Sendable {
    enum Scope: Sendable {
        case core, features, infrastructure, sources, swiftAll, app, appOutsideComposition, config,
            unknownSources

        func contains(_ path: String) -> Bool {
            let swift = path.hasSuffix(".swift")
            let inSources = path.hasPrefix("Sources/") && swift
            let inApp = path.hasPrefix("App/") && swift
            switch self {
            case .core: return path.hasPrefix("Sources/Core/") && swift
            case .features: return path.hasPrefix("Sources/Features/") && swift
            case .infrastructure: return path.hasPrefix("Sources/Infrastructure/") && swift
            case .sources: return inSources
            case .swiftAll: return inSources || inApp
            case .app: return inApp
            case .appOutsideComposition: return inApp && path != ArchitectureRules.compositionRoot
            case .config:
                return !swift
                    && ArchitectureRules.configExtensions.contains(
                        String(path.split(separator: ".").last ?? ""))
            case .unknownSources:
                return inSources
                    && !ArchitectureRules.knownModules.contains { path.hasPrefix("Sources/\($0)/") }
            }
        }
    }

    enum Text: Sendable {
        case path, raw, code, codeAndStrings
    }

    let id: String
    let scope: Scope
    let text: Text
    let pattern: String
    let message: String
    var exemptMarker: String?

    init(
        id: String, scope: Scope, text: Text, pattern: String, message: String,
        exemptMarker: String? = nil
    ) {
        self.id = id
        self.scope = scope
        self.text = text
        self.pattern = pattern
        self.message = message
        self.exemptMarker = exemptMarker
    }
}

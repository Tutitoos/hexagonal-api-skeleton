import Foundation

enum GateError: Error, CustomStringConvertible {
    case missingModule(String)
    case noSwiftSources

    var description: String {
        switch self {
        case .missingModule(let name):
            "Sources/\(name) is missing; the gate refuses to pass an incomplete tree"
        case .noSwiftSources:
            "no Swift files under Sources/; the gate refuses to pass an empty scan"
        }
    }
}

/// Reads the package tree: Swift files under Sources/ and App/, plus configuration files anywhere.
/// Walks with relative paths, so symlinked or firmlinked roots such as /tmp cannot skew the result.
enum SourceTree {
    /// testdata/ holds the deliberately bad legacy fixtures, which keep their violations on purpose.
    static let skippedDirectories: Set<String> = [
        ".build", ".git", ".swiftpm", "DerivedData", "testdata",
    ]

    static func load(root: URL) throws -> [SourceFile] {
        guard let walker = FileManager.default.enumerator(atPath: root.path(percentEncoded: false))
        else {
            throw GateError.noSwiftSources
        }
        var files: [SourceFile] = []
        while let relative = walker.nextObject() as? String {
            let name = String(relative.split(separator: "/").last ?? "")
            let isDirectory =
                (walker.fileAttributes?[.type] as? FileAttributeType) == .typeDirectory
            if isDirectory {
                if skippedDirectories.contains(name) || name.hasSuffix(".xcodeproj")
                    || name.hasSuffix(".xcworkspace")
                {
                    walker.skipDescendants()
                }
                continue
            }
            let isSwift =
                relative.hasSuffix(".swift")
                && (relative.hasPrefix("Sources/") || relative.hasPrefix("App/"))
            let isConfig = ArchitectureRules.configExtensions.contains(
                URL(fileURLWithPath: relative).pathExtension)
            guard isSwift || isConfig else { continue }
            let text = try String(contentsOf: root.appending(path: relative), encoding: .utf8)
            files.append(SourceFile(path: relative, text: text))
        }
        try requireCompleteSources(files)
        return files.sorted { $0.path < $1.path }
    }

    private static func requireCompleteSources(_ files: [SourceFile]) throws {
        let swiftSources = files.filter { $0.path.hasPrefix("Sources/") }
        guard !swiftSources.isEmpty else { throw GateError.noSwiftSources }
        for module in ArchitectureRules.knownModules.sorted()
        where !swiftSources.contains(where: { $0.path.hasPrefix("Sources/\(module)/") }) {
            throw GateError.missingModule(module)
        }
    }
}

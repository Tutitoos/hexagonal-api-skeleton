import Foundation
import Testing

@testable import ArchitectureGate

/// One planted violation. It must trip its rule and no other rule.
struct PlantedCase: Sendable, CustomTestStringConvertible {
    let rule: String
    let files: [SourceFile]

    var testDescription: String { rule }
}

/// Code that looks close to a rule but is allowed. It must produce no findings at all.
struct NearMissCase: Sendable, CustomTestStringConvertible {
    let name: String
    let files: [SourceFile]

    var testDescription: String { name }
}

private func file(_ path: String, _ text: String) -> SourceFile {
    SourceFile(path: path, text: text)
}

private let planted: [PlantedCase] = [
    PlantedCase(rule: "core-imports", files: [file("Sources/Core/Leak.swift", "import SwiftUI\n")]),
    PlantedCase(
        rule: "features-no-infrastructure",
        files: [file("Sources/Features/Leak.swift", "import Infrastructure\n")]),
    PlantedCase(
        rule: "infrastructure-no-features",
        files: [file("Sources/Infrastructure/Leak.swift", "import Features\n")]),
    PlantedCase(
        rule: "uikit-confined", files: [file("Sources/Features/Kit.swift", "import UIKit\n")]),
    PlantedCase(
        rule: "core-no-clock", files: [file("Sources/Core/Clock.swift", "let now = Date()\n")]),
    PlantedCase(
        rule: "core-no-random", files: [file("Sources/Core/Ids.swift", "let id = UUID()\n")]),
    PlantedCase(
        rule: "no-dispatch-queue",
        files: [file("Sources/Infrastructure/Queue.swift", "DispatchQueue.main.async {}\n")]),
    PlantedCase(rule: "no-print", files: [file("Sources/Features/Debug.swift", "print(\"x\")\n")]),
    PlantedCase(
        rule: "no-try-bang",
        files: [file("Sources/Infrastructure/Bang.swift", "let value = try! make()\n")]),
    PlantedCase(
        rule: "no-as-bang",
        files: [file("Sources/Infrastructure/Cast.swift", "let text = value as! String\n")]),
    PlantedCase(
        rule: "no-arbitrary-loads",
        files: [file("App/Info.plist", "<key>NSAllowsArbitraryLoads</key>\n<true/>\n")]
    ),
    PlantedCase(
        rule: "no-userdefaults",
        files: [file("Sources/Infrastructure/Prefs.swift", "let store = UserDefaults.standard\n")]),
    PlantedCase(
        rule: "unchecked-needs-justification",
        files: [
            file("Sources/Infrastructure/Box.swift", "final class Box: @unchecked Sendable {}\n")
        ]
    ),
    PlantedCase(
        rule: "no-task-detached",
        files: [file("Sources/Features/Work.swift", "func start() { Task.detached {} }\n")]),
    PlantedCase(
        rule: "no-http-literal",
        files: [
            file("Sources/Infrastructure/Endpoint.swift", "let base = \"http://api.example.com\"\n")
        ]
    ),
    PlantedCase(
        rule: "no-junk-file-names",
        files: [file("Sources/Infrastructure/utils.swift", "let value = 1\n")]),
    PlantedCase(
        rule: "composition-root-only", files: [file("App/Routing.swift", "import Infrastructure\n")]
    ),
    PlantedCase(
        rule: "config-in-composition-root",
        files: [file("App/TasksApp.swift", "let bundle = Bundle.main\n")]),
    PlantedCase(rule: "layout", files: [file("Sources/Misc/Thing.swift", "let value = 1\n")]),
]

private let commentedNotes = """
    // Date() and UUID() are forbidden here, and so is print(x).
    let text = "try! as! DispatchQueue UserDefaults Task.detached"
    /* Date.now and .random */

    """

private let nearMisses: [NearMissCase] = [
    NearMissCase(
        name: "comments and strings are not code",
        files: [file("Sources/Core/Notes.swift", commentedNotes)]),
    NearMissCase(
        name: "parsing a UUID string is not generating one",
        files: [
            file("Sources/Core/Parse.swift", "let parsed = UUID(uuidString: raw)\n")
        ]),
    NearMissCase(
        name: "a method named print is not the global print",
        files: [
            file("Sources/Features/Methods.swift", "logger.print(\"x\")\n")
        ]),
    NearMissCase(
        name: "a justified unchecked conformance",
        files: [
            file(
                "Sources/Infrastructure/Box.swift",
                "// justified: every access holds the lock\nfinal class Box: @unchecked Sendable {}\n"
            )
        ]),
    NearMissCase(
        name: "the composition root may wire everything",
        files: [
            file(
                "App/Composition.swift",
                "import Core\nimport Features\nimport Infrastructure\nlet bundle = Bundle.main\n")
        ]),
    NearMissCase(
        name: "Foundation is the only import Core may use",
        files: [
            file("Sources/Core/Values.swift", "import Foundation\n")
        ]),
    NearMissCase(
        name: "a parameter named random is not a random source",
        files: [
            file("Sources/Core/Pick.swift", "func pick(random: Bool) -> Bool { random }\n")
        ]),
]

@Suite struct ArchitectureGateTests {
    @Test(arguments: planted)
    func aPlantedViolationFiresItsRuleAndNoOther(_ item: PlantedCase) throws {
        let fired = Set(try ArchitectureRules.scan(item.files).map(\.rule))
        #expect(fired == [item.rule])
    }

    @Test func everyRuleHasAPlantedCase() throws {
        let covered = Set(planted.map(\.rule))
        let rules = Set(ArchitectureRules.all.map(\.id))
        #expect(covered == rules)
    }

    @Test(arguments: nearMisses)
    func aNearMissIsNotAViolation(_ item: NearMissCase) throws {
        #expect(try ArchitectureRules.scan(item.files).isEmpty)
    }

    @Test func theRealTreeIsClean() throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
        let files = try SourceTree.load(root: root)
        #expect(!files.isEmpty)
        #expect(try ArchitectureRules.scan(files).isEmpty)
    }
}

// swift-tools-version: 6.2
import PackageDescription

let strict: [SwiftSetting] = [.enableUpcomingFeature("ExistentialAny")]

let package = Package(
    name: "TasksKit",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [
        .library(name: "Core", targets: ["Core"]),
        .library(name: "Infrastructure", targets: ["Infrastructure"]),
        .library(name: "Features", targets: ["Features"]),
    ],
    targets: [
        .target(name: "Core", swiftSettings: strict),
        .target(name: "Infrastructure", dependencies: ["Core"], swiftSettings: strict),
        .target(
            name: "Features",
            dependencies: ["Core"],
            swiftSettings: strict + [.defaultIsolation(MainActor.self)]
        ),
        .executableTarget(
            name: "ArchitectureGate", path: "Tools/ArchitectureGate", swiftSettings: strict),
        .target(
            name: "TestSupport", dependencies: ["Core"], path: "Tests/TestSupport",
            swiftSettings: strict),
        .testTarget(
            name: "CoreTests", dependencies: ["Core", "TestSupport"], swiftSettings: strict),
        .testTarget(
            name: "InfrastructureTests",
            dependencies: ["Infrastructure", "TestSupport"],
            swiftSettings: strict
        ),
        .testTarget(
            name: "FeaturesTests",
            dependencies: ["Features", "TestSupport"],
            swiftSettings: strict + [.defaultIsolation(MainActor.self)]
        ),
        .testTarget(
            name: "ArchitectureGateTests", dependencies: ["ArchitectureGate"], swiftSettings: strict
        ),
    ],
    swiftLanguageModes: [.v6]
)

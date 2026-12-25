// swift-tools-version: 6.0
import PackageDescription

// The apps compile Sources directly. Test the exact same Foundation files
// on the host without an app, any signing identity or a simulator.
let package = Package(
    name: "HomefellowApple",
    platforms: [.macOS(.v15), .iOS(.v18)],
    targets: [
        .target(name: "HouseholdValues", path: "Sources/Values"),
        .testTarget(name: "HouseholdValuesTests", dependencies: ["HouseholdValues"]),
    ]
)

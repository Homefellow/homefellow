// swift-tools-version: 6.0
import PackageDescription

// test-apple-linux.sh mounts the original app files at SwiftPM's standard paths.
// Keep the app module and test bundle names used by Xcode.
let package = Package(
    name: "HomefellowLinuxChecks",
    targets: [
        // Reuse the offline request checker in NativeWireTests.swift as the entry point.
        .executableTarget(name: "Homefellow", swiftSettings: [.define("CLIENT_EXCHANGES")]),
        .testTarget(name: "HomefellowTests", dependencies: ["Homefellow"]),
    ],
    swiftLanguageModes: [.v5]
)

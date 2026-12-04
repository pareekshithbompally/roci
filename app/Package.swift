// swift-tools-version: 6.2
// The Swift side of the app (docs/conventions.md): the backend's FFI and bindings, the client the features call, the
// theme and components, and the features. The Mac shell in macos/ links Client, UI and Features.

import PackageDescription

let package = Package(
    name: "App",
    // The minimum macOS is written in .cargo/config.toml (docs/adr/0022); scripts/build-macos.sh checks this matches.
    platforms: [.macOS(.v26)],
    products: [
        .library(name: "Client", targets: ["Client"]),
        .library(name: "UI", targets: ["UI"]),
        .library(name: "Features", targets: ["Features"]),
    ],
    dependencies: [
        // LaTeX drawn natively (docs/adr/0024).
        .package(url: "https://github.com/mgriebling/SwiftMath", exact: "1.8.0")
    ],
    targets: [
        .binaryTarget(name: "FFI", path: "Sources/FFI/BackendFFI.xcframework"),
        .target(
            name: "Bindings",
            dependencies: ["FFI"],
            linkerSettings: [
                .linkedLibrary("c++"),
                .linkedFramework("Accelerate"),
                .linkedFramework("AVFoundation"),
                .linkedFramework("AppKit"),
                .linkedFramework("CoreAudio"),
                .linkedFramework("CoreMedia"),
                .linkedFramework("Foundation"),
                .linkedFramework("IOKit"),
                .linkedFramework("Metal"),
                .linkedFramework("MetalKit"),
                .linkedFramework("ScreenCaptureKit"),
                .linkedFramework("Security"),
                .linkedFramework("SystemConfiguration"),
            ]
        ),
        .target(name: "Client", dependencies: ["Bindings"]),
        .target(
            name: "UI", dependencies: [.product(name: "SwiftMath", package: "SwiftMath")],
            resources: [.process("Resources")]),
        .target(name: "Features", dependencies: ["Client", "UI"]),
        .testTarget(name: "ClientTests", dependencies: ["Client", "Bindings"]),
        .testTarget(name: "UIComponentTests", dependencies: ["UI"]),
        .testTarget(name: "FeaturesTests", dependencies: ["Features", "Client"]),
    ]
)

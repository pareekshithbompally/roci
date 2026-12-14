// swift-tools-version: 6.2
// The Swift side of the app (docs/conventions.md): the backend's FFI and bindings, the client the features call, the
// theme and components, and the features. The Mac shell in macos/ links Client, UI and Features.

import PackageDescription

let package = Package(
    name: "App",
    // The minimum macOS is written in .cargo/config.toml (docs/adr/0022); scripts/build-macos.sh checks this matches.
    platforms: [.macOS(.v26)],
    products: [
        .library(name: "Gallery", targets: ["Gallery"]),
        .library(name: "Client", targets: ["Client"]),
        .library(name: "UI", targets: ["UI"]),
        .library(name: "Features", targets: ["Features"]),
    ],
    dependencies: [
        // LaTeX drawn natively (docs/adr/0024, 0029): 1.7.x, the line the Markdown engine's LaTeX bridge is held to.
        .package(url: "https://github.com/mgriebling/SwiftMath", exact: "1.7.3"),
        // Markdown written and read on the system text view (docs/adr/0029): our private fork, with the outline events.
        .package(
            url: "https://github.com/pareekshithbompally/swift-markdown-engine",
            revision: "1e73d11543780ade1991ac4586ef82201b37b993"),
        // Design checks, development and tests only (docs/adr/0025): every #Preview becomes a snapshot test (Prefire on
        // swift-snapshot-testing); the previews browse as a gallery (SnapshotPreviews' PreviewGallery).
        .package(url: "https://github.com/BarredEwe/Prefire", exact: "6.6.2"),
        .package(url: "https://github.com/pointfreeco/swift-snapshot-testing", exact: "1.19.7"),
        .package(url: "https://github.com/getsentry/SnapshotPreviews", exact: "0.20.0"),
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
            name: "UI",
            dependencies: [
                .product(name: "SwiftMath", package: "SwiftMath"),
                .product(name: "MarkdownEngine", package: "swift-markdown-engine"),
                .product(name: "MarkdownEngineCodeBlocks", package: "swift-markdown-engine"),
                .product(name: "MarkdownEngineLatex", package: "swift-markdown-engine"),
            ],
            resources: [.process("Resources")]),
        // Resources: the acknowledgements and the licence texts About shows.
        .target(name: "Features", dependencies: ["Client", "UI"], resources: [.process("Resources")]),
        /// The component gallery: every #Preview in UI and Features, browsable (docs/adr/0025). Linked only by the
        /// Gallery app target, never by the shipping app.
        .target(
            name: "Gallery",
            dependencies: ["UI", "Features", .product(name: "PreviewGallery", package: "SnapshotPreviews")]),
        .testTarget(name: "ClientTests", dependencies: ["Client", "Bindings"]),
        .testTarget(
            name: "UIComponentTests",
            dependencies: [
                "UI", .product(name: "SnapshotTesting", package: "swift-snapshot-testing"),
                .product(name: "Prefire", package: "Prefire"),
            ],
            exclude: ["__Snapshots__"],
            plugins: [.plugin(name: "PrefireTestsPlugin", package: "Prefire")]),
        .testTarget(name: "FeaturesTests", dependencies: ["Features", "Client"]),
    ]
)

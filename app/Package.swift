// swift-tools-version: 6.2

// The Swift side of the app: the backend's bindings, the client, the UI kit and the features.

import PackageDescription

let package = Package(
    name: "App",
    // The minimum macOS is written in .cargo/config.toml (docs/adr/0022); scripts/build-macos.sh checks this matches.
    platforms: [.macOS(.v26), .iOS(.v26)],
    products: [
        .library(name: "Gallery", targets: ["Gallery"]),
        .library(name: "Client", targets: ["Client"]),
        .library(name: "BackendClients", targets: ["BackendClients"]),
        .library(name: "Typing", targets: ["Typing"]),
        .library(name: "UI", targets: ["UI"]),
        .library(name: "Features", targets: ["Features"]),
    ],
    dependencies: [
        // LaTeX drawn natively (docs/adr/0024, 0029): 1.7.x, the line the Markdown engine's LaTeX bridge is held to.
        .package(url: "https://github.com/mgriebling/SwiftMath", exact: "1.7.3"),
        // Markdown written and read on the system text view (docs/adr/0029): our private fork, with the outline events.
        .package(
            url: "https://github.com/pareekshithbompally/swift-markdown-engine",
            revision: "b99bb3b99c73fa1a770e1568bb7fa2a616f7d401"),
        // Development only (docs/adr/0025): the previews browse as a gallery (SnapshotPreviews' PreviewGallery).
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
                .linkedFramework("AudioToolbox"),
                .linkedFramework("AVFAudio", .when(platforms: [.iOS])),
                .linkedFramework("AppKit", .when(platforms: [.macOS])),
                .linkedFramework("CoreAudio", .when(platforms: [.macOS])),
                .linkedFramework("CoreMedia", .when(platforms: [.macOS])),
                .linkedFramework("Foundation"),
                .linkedFramework("IOKit", .when(platforms: [.macOS])),
                .linkedFramework("Metal"),
                .linkedFramework("MetalKit"),
                .linkedFramework("ScreenCaptureKit", .when(platforms: [.macOS])),
                .linkedFramework("Security"),
                .linkedFramework("SystemConfiguration"),
            ]
        ),
        .target(name: "Client"),
        // How the iPhone's keyboard reads taps and swipes as words, with its list of words (docs/adr/0050).
        .target(name: "Typing", resources: [.copy("Resources/English.words"), .copy("Resources/Unoffered.txt")]),
        // The backend as each app reaches it: in this process on the Mac, on the paired Mac from an iPhone (docs/adr/0044).
        .target(name: "BackendClients", dependencies: ["Client", "Bindings"]),
        .target(
            name: "UI",
            dependencies: [
                .product(name: "SwiftMath", package: "SwiftMath"),
                .product(
                    name: "MarkdownEngine", package: "swift-markdown-engine", condition: .when(platforms: [.macOS])),
                .product(
                    name: "MarkdownEngineCodeBlocks", package: "swift-markdown-engine",
                    condition: .when(platforms: [.macOS])),
                .product(
                    name: "MarkdownEngineLatex", package: "swift-markdown-engine", condition: .when(platforms: [.macOS])
                ),
            ],
            resources: [.process("Resources")]),
        // Resources: the acknowledgements and the licence texts About shows.
        .target(name: "Features", dependencies: ["Client", "UI"], resources: [.process("Resources")]),
        /// The component gallery: every #Preview in UI and Features, browsable (docs/adr/0025).
        .target(
            name: "Gallery",
            dependencies: ["UI", "Features", .product(name: "PreviewGallery", package: "SnapshotPreviews")]),
        .testTarget(name: "ClientTests", dependencies: ["Client", "BackendClients", "Bindings"]),
        .testTarget(name: "TypingTests", dependencies: ["Typing"]),
        .testTarget(name: "UIComponentTests", dependencies: ["UI"]),
        .testTarget(name: "FeaturesTests", dependencies: ["Features", "Client", "BackendClients"]),
    ]
)

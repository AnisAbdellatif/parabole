// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "ParaboleKit",
    platforms: [
        .tvOS(.v17),
        .iOS(.v17),
        .macOS(.v14),
    ],
    products: [
        .library(
            name: "ParaboleKit",
            targets: ["ParaboleKit"]
        ),
    ],
    targets: [
        .binaryTarget(
            name: "ParaboleFFI",
            path: "../ParaboleFFI.xcframework"
        ),
        .target(
            name: "ParaboleFFIBindings",
            dependencies: ["ParaboleFFI"],
            linkerSettings: [
                .linkedLibrary("resolv"),
                .linkedFramework("SystemConfiguration"),
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
        .target(
            name: "ParaboleKit",
            dependencies: ["ParaboleFFIBindings"]
        ),
        .testTarget(
            name: "ParaboleKitTests",
            dependencies: ["ParaboleKit"]
        ),
    ]
)

// swift-tools-version: 5.9
// The swift-tools-version declares the minimum version of Swift required to build Qelya (LiquidCardsOS v0.5.0).

import PackageDescription

let package = Package(
    name: "LiquidCardsOS",
    defaultLocalization: "fr",
    platforms: [
        .iOS(.v17)
    ],
    products: [
        .library(
            name: "LiquidCardsOS",
            targets: ["LiquidCardsOS"]
        )
    ],
    dependencies: [],
    targets: [
        .target(
            name: "LiquidCardsOS",
            dependencies: [],
            path: "Sources/LiquidCardsOS",
            swiftSettings: [
                .enableExperimentalFeature("StrictConcurrency")
            ]
        )
    ]
)

// swift-tools-version: 5.10
// The swift-tools-version declares the minimum version of Swift required to build LiquidCardsOS.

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

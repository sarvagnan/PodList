// swift-tools-version: 6.4
import PackageDescription
import Foundation

let audioDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent(".build/audio").path

let package = Package(
    name: "PodList",
    defaultLocalization: "en",
    platforms: [.macOS(.v26), .iOS(.v26), .tvOS(.v26)],
    products: [
        .library(name: "PodListDomain", targets: ["PodListDomain"]),
        .library(name: "PodListData", targets: ["PodListData"]),
        .library(name: "PodListUI", targets: ["PodListUI"]),
        .executable(name: "PodListMac", targets: ["PodListMac"]),
        .executable(name: "PodListShare", targets: ["PodListShare"]),
        .executable(name: "podlist-mcp", targets: ["PodListMCPBridge"])
    ],
    targets: [
        .target(name: "PodListAudio", linkerSettings: [
            .unsafeFlags(["-L", audioDir, "-lpodlist_audio"], .when(platforms: [.macOS]))
        ]),
        .target(name: "PodListDomain", resources: [.copy("Resources/operation.schema.json")]),
        .target(name: "PodListData", dependencies: ["PodListDomain"], linkerSettings: [.linkedLibrary("sqlite3"), .linkedLibrary("z")]),
        .target(name: "PodListAutomation"),
        .target(name: "PodListUI", dependencies: ["PodListAudio", "PodListDomain", "PodListData", "PodListAutomation"], resources: [.process("Resources")]),
        .executableTarget(name: "PodListMCPBridge", dependencies: ["PodListAutomation"]),
        .executableTarget(name: "PodListMac", dependencies: ["PodListUI"]),
        // A Mac appex starts at the system extension entry point.
        .executableTarget(name: "PodListShare",
                          swiftSettings: [.unsafeFlags(["-application-extension"], .when(platforms: [.macOS]))],
                          linkerSettings: [.unsafeFlags(["-Xlinker", "-e", "-Xlinker", "_NSExtensionMain",
                                                        "-Xlinker", "-application_extension"], .when(platforms: [.macOS]))]),
        .executableTarget(name: "BenchUpsert", dependencies: ["PodListData", "PodListDomain"], path: "Benchmarks/Upsert"),
        .target(name: "ProtocolTestSupport", dependencies: ["PodListDomain"], path: "Tests/ProtocolTestSupport"),
        .target(name: "SyncBenchmarkSupport", path: "Tests/SyncBenchmarkSupport", linkerSettings: [.linkedLibrary("sqlite3")]),
        .testTarget(name: "PodListDomainTests", dependencies: ["PodListDomain", "ProtocolTestSupport"]),
        .testTarget(name: "PodListDataTests", dependencies: ["PodListData", "ProtocolTestSupport"]),
        .testTarget(name: "PodListUITests", dependencies: ["PodListUI", "PodListData", "PodListDomain", "PodListAutomation", "ProtocolTestSupport", "SyncBenchmarkSupport"])
    ],
    swiftLanguageModes: [.v6]
)

// Only the GPUI app embeds the dynamic session bridge. Keep the native app's
// normal dependency graph and bundle products unchanged.
#if os(macOS)
if Context.environment["PODLIST_BUILD_GPUI"] == "1" {
    package.products.append(.library(name: "PodListGPUI", type: .dynamic, targets: ["PodListGPUI"]))
    package.targets.append(.target(name: "PodListGPUI", dependencies: [
        "PodListUI", "PodListDomain", "PodListData", "PodListAutomation"
    ]))
}
#endif

// swift-tools-version: 5.9
import PackageDescription
let package = Package(name: "StudioKit", platforms: [.macOS(.v14)],
    products: [.library(name: "StudioKit", targets: ["StudioKit"])],
    targets: [.target(name: "StudioKit"), .testTarget(name: "StudioKitTests", dependencies: ["StudioKit"])])

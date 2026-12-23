import PodListCore
@testable import PodListData

/// The names that the upgrade tests and `RustUpgradeBenchmark` use.
typealias RustUpgradeHandoff = SharedLibraryHandoff

final class RustUpgradeSecrets: CoreSecretsStore {
    func read(account: String) throws -> String? { nil }
    func write(account: String, secret: String) throws { throw CoreFfiError.Message(detail: "An upgrade must not change credentials") }
    func delete(account: String) throws { throw CoreFfiError.Message(detail: "An upgrade must not change credentials") }
}

extension RustUpgradeContents {
    /// Without what a handoff adds to Swift's file while Rust has the Library.
    var unfenced: Self {
        var contents = self
        contents.schema = schema.filter { !$0.key.hasPrefix("shared_library_fence_") }
        contents.tables["sync_meta"] = tables["sync_meta"]?.filter { $0["key"] != .text(LibraryFence.key) }
        return contents
    }
}

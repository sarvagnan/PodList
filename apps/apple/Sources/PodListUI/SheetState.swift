import Combine

/// StateObject evaluates the draft loader once for the mounted form.
@MainActor
final class SheetState<Value>: ObservableObject {
    @Published var value: Value

    init(_ value: Value) { self.value = value }
}

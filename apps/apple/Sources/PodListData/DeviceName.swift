import Synchronization

/// What the other Devices call this one, as in "Playing on iPhone". Set at launch.
public enum DeviceName {
    private static let value = Mutex("PodList Apple")
    public static var current: String {
        get { value.withLock { $0 } }
        set { value.withLock { $0 = newValue } }
    }
}

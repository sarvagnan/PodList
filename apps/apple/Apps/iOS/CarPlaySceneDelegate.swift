import CarPlay
import PodListUI
import UIKit

/// The CarPlay audio scene, named in Info.plist. Needs the com.apple.developer.carplay-audio entitlement to run.
final class CarPlaySceneDelegate: UIResponder, CPTemplateApplicationSceneDelegate {
    private var library: CarPlayLibrary?

    func templateApplicationScene(_ templateApplicationScene: CPTemplateApplicationScene,
                                  didConnect interfaceController: CPInterfaceController) {
        let library = CarPlayLibrary(app: PodListSession.app, interface: interfaceController)
        self.library = library
        library.connect()
    }

    func templateApplicationScene(_ templateApplicationScene: CPTemplateApplicationScene,
                                  didDisconnectInterfaceController interfaceController: CPInterfaceController) {
        library?.disconnect()
        library = nil
    }
}

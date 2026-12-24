import PodListUI
import SwiftUI

struct PhoneWindow: View {
    @State private var sharedURL: URL?
    private let app = PodListSession.app

    var body: some View {
        PodListPhoneRoot(app: app, sharedURL: $sharedURL)
            .task(id: app.library?.snapshot.isReady == true ? app.library?.deviceID : nil) {
                await PhoneWidgets.follow(app)
            }
            .modifier(SharedLinksReview(ready: app.library?.snapshot.isReady == true, sharedURL: $sharedURL))
    }
}

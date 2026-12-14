import UIKit
import UniformTypeIdentifiers
import SwiftUI

final class ShareController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        let providers = (extensionContext?.inputItems as? [NSExtensionItem] ?? [])
            .flatMap { $0.attachments ?? [] }
            .filter { $0.hasItemConformingToTypeIdentifier(UTType.url.identifier) }
        let content = SharePreview(provider: providers.count == 1 ? providers.first : nil) { [weak self] saved in
            if saved { self?.extensionContext?.completeRequest(returningItems: nil) }
            else { self?.extensionContext?.cancelRequest(withError: CocoaError(.userCancelled)) }
        }
        let host = UIHostingController(rootView: content)
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleHeight, .flexibleWidth]
        view.addSubview(host.view)
        host.didMove(toParent: self)
    }
}

private struct SharePreview: View {
    let provider: NSItemProvider?
    let finish: (Bool) -> Void
    @State private var url: URL?
    @State private var error: String?
    @State private var sent = false

    var body: some View {
        NavigationStack {
            Form {
                if let url {
                    Section {
                        Text(url.absoluteString).textSelection(.enabled)
                    } footer: {
                        Text("Open PodList to review this link. Choose whether to subscribe or add an Episode there.")
                    }
                    Button("Send to PodList") {
                        do { try PhoneExchange.stage(url); sent = true; finish(true) }
                        catch { self.error = "Couldn’t save this link. Check that PodList has access to its shared storage." }
                    }.disabled(sent)
                } else if error == nil { ProgressView("Reading Link…") }
                if let error { Text(error).foregroundStyle(.red) }
            }
            .navigationTitle("Send to PodList")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { finish(false) } } }
            .task {
                guard let provider else { error = "Share one podcast or Episode link."; return }
                provider.loadObject(ofClass: NSURL.self) { item, _ in
                    let candidate = item as? URL
                    Task { @MainActor in
                        guard let candidate, PhoneExchange.accepts(candidate) else {
                            error = "Choose a web link without a username or password."
                            return
                        }
                        url = candidate
                    }
                }
            }
        }
    }
}

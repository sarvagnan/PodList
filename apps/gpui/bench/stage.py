"""Instrument a disposable copy. Never modify or re-sign the user's apps."""
from pathlib import Path
import shutil

here = Path(__file__).resolve().parent
source = here.parents[1] / "apple"
target = here.parent / "target/full/apple"
for folder in ["Sources", "Tests", "Benchmarks", "Resources", ".build/audio", ".build/core"]:
    shutil.copytree(source / folder, target / folder, dirs_exist_ok=True)
shutil.copy2(source / "Package.swift", target)
ui = target / "Sources/PodListUI"
shutil.copy2(here / "native.swift", ui / "DesktopTrial.swift")
def patch(p, old, new):
    text = p.read_text()
    assert old in text, (p, old)
    p.write_text(text.replace(old, new))
patch(ui / "MacWindow.swift", ".task { await app.start() }", ".task { await DesktopTrial.run(app, window) }")
patch(ui / "NativeEpisodeCell.swift", 'private var liveEpisodeID = ""', 'private(set) var liveEpisodeID = ""')
patch(ui / "EpisodeInspector.swift", '.accessibilityIdentifier("inspector.episodeTitle")', '''.accessibilityIdentifier("inspector.episodeTitle")
            .onGeometryChange(for: String.self) { proxy in
                proxy.size.width > 0 ? row.title : ""
            } action: { title in DesktopTrial.heading(title) }''')
mac = target / "Sources/PodListMac/PodListMac.swift"
patch(mac, ".defaultSize(width: 1180, height: 760)", ".defaultSize(width: 1280, height: 800)")
patch(mac, "NSApplication.shared.activate()", "NSApplication.shared.setActivationPolicy(.accessory)")
patch(mac, "setActivationPolicy(.regular)", "setActivationPolicy(.accessory)")
patch(mac, "delegate.model = model", """delegate.model = model
                    for window in NSApp.windows where window.contentView != nil {
                        window.alphaValue = 0
                        window.ignoresMouseEvents = true
                    }""")

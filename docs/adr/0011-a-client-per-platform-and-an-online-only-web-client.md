# A client per platform, and an online-only web client

> What this says about Electron is superseded by [ADR 0018](0018-gpui-replaces-electron.md), 26 Dec 2026: the GPUI app is the client for Windows, Linux and other desktops. The rest stands.

PodList was one React build shipped as an installable PWA and an Electron app, with SQLite in the browser on both (ADR 0005). That local database allows one tab at a time, so a web client built on it could never behave like a web page: a second tab met an "open in another tab" wall. It exists for offline use, and offline use belongs to apps. So each platform gets its own client (decided 8 Nov 2026):

- **Web:** an online-only client that talks to the server. No local database, no offline, no install as a PWA. Any number of tabs work; pressing Play in one stops the others, as on Spotify's web player. Coordination is between tabs only; other Devices stay independent and sync Positions as they do now.
- **Android:** a fully native Kotlin app. **macOS, iOS and iPadOS:** one fully native SwiftUI codebase. All of them keep a local database, listen offline and keep working when the server can't be reached.
- **Electron:** stays, as the client for Windows, Linux and any desktop without its own native app, keeping its local database and offline use. It also keeps running on the Mac, where the native app is the one we recommend.

Agents and automation drive each client through what its platform offers: the Mac and Electron apps run an MCP server, the Apple apps expose App Intents (Shortcuts, Siri, Spotlight), and the Android app exposes the Android equivalent, settled in the platform plan. The web client has none.

The PWA is retired when the web client goes online-only. That switch doesn't wait for the Android app, because nobody depends on the PWA's offline listening yet.

This reverses ADR 0005's "one code path": the web client and Electron share the React screens over two data layers (server-backed and local), and the native clients are separate codebases, so ADR 0007's Capacitor step is dropped. The native clients reimplement the domain rules and pass the language-neutral conformance vectors (ADR 0007), which become their definition of correct behaviour. The cost, accepted for platform-correct apps, is three UI codebases to maintain (React, Kotlin, SwiftUI), and new server read APIs for what the web client used to query locally.

# GPUI replaces Electron

The Electron app is removed (decided 26 Dec 2026). It was the client for Windows, Linux and any desktop without its own native app (ADR 0011). [The GPUI app](../../apps/gpui/README.md) now is. On the Mac, the native app stays the one we recommend.

Nobody uses the Electron app. Keeping it cost a second data layer in the web client, with its own SQLite, sync, feed reading and downloads, all written again in TypeScript beside the shared Rust core. Every feature and fix had to be made there too, or hidden.

We had planned to wait until GPUI was checked on real Windows and Linux machines. We dropped that condition, because there is nobody to keep on Electron meanwhile. The checks remain as separate work.

## Consequences

- `packages/web` has one build, the online client. It has no Library of its own, no downloads and no MCP server.
- The TypeScript rules in `packages/domain` and `packages/feeds` stay. The Node server uses them, and they write the vectors every client must pass.
- The Device kind `desktop` stays. GPUI and the Apple apps register with it. The protocol doesn't change.
- An Electron profile on a computer is left as it is. Nothing reads it any more. A Library that was connected to a server is on that server, apart from edits it never sent. One that never was stays in that profile, and bringing it over needs a build from before the removal (`61972bb4`).
- Sharing to PodList from other apps, search from the desktop, a tray icon and several windows were open questions for Electron. GPUI has none of them, and they are not decided.
- Other records here still name Electron, such as ADR 0012 and ADR 0016. Read GPUI there, except for how Electron stored things.

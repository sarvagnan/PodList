# PodList Rust server

This is the production Unix server for PodList protocol 14 clients. Node remains available for compatibility testing and rollback. The Rust binary includes SQLite with FTS5, the pairing UI, OpenAPI, and the schema and migration manifests. It uses the Rust core reducer, protocol rules, feed and chapter parsers, identity matching, polling policy, OPML codec and view compiler. It needs a CA certificate store for HTTPS. The separately built web app is optional.

## Build and launch privately

From the repository root on Linux, with stable Rust, a C toolchain and Make installed, run the following. The locked build was tested with Rust 1.97.1.

```sh
make -C packages/server-rust build
umask 077
data=$(mktemp -d)
HOST=127.0.0.1 PORT=8787 DATABASE_PATH="$data/library.db" \
  packages/server-rust/target/release/podlist-server
```

Visit `http://127.0.0.1:8787/devices` and use the private setup file next to the database, ending in `.access.setup`. The first pairing creates an administrator. Keep the setup file private. It is removed on enrollment. An administrator can invite another browser or native client, issue a recovery code, manage roles, revoke devices and inspect sharing. Browser clients use HttpOnly cookies and same-origin writes. Native clients present bearer tokens. The server requires an exact Origin on WebSocket upgrades, including native upgrades.

`GET /api/health` returns the protocol version and optional release identifier. Check `X-PodList-Pairing` for `required` or `paired`. The device pages and access exchange are available before pairing. Library APIs, media, the web shell and `/api/openapi.json` require a paired device. There is no fixture or development bypass.

### Configuration

| Variable | Default and purpose |
|---|---|
| `HOST`, `PORT` | `127.0.0.1`, `8787`. Use a trusted HTTPS proxy for remote access. |
| `DATABASE_PATH` | `data/podlist.db`, relative to the process working directory. Set an absolute path for a service. |
| `WEB_ROOT` | Unset disables the app shell. Use the built `packages/web/dist` with its optional precompressed sidecars. |
| `ARTWORK_DIR` | `artwork` next to the library. This disposable cache contains originals, WebP and AVIF derivatives and negative entries. |
| `BACKUP_DIR`, `BACKUP_KEEP` | Backups are off until a dedicated directory is configured. Keep the latest 14 by default. The count must be positive. |
| `PODLIST_RELEASE`, `PODLIST_LOG` | Release label for health checks. Set log level to `quiet` to suppress normal request timings. Errors and background job messages remain visible on stderr. |
| `PODLIST_ORIGIN` | Canonical public HTTPS origin without a path or trailing slash. Restricts proxied Host and sets invitation links. |
| `PODLIST_TAILSCALE_OWNER` | Optional exact Tailscale login for initial claim on an unclaimed server. Requires a loopback listener and a configured HTTPS origin under `.ts.net`. |
| `PODLIST_MANAGE_TAILSCALE` | Set to `1` only to allow administrators to toggle the matching Tailscale Serve mapping on port 443. Requires local operator access. |
| `PODCASTINDEX_KEY`, `PODCASTINDEX_SECRET` | Optional pair for Podcast Index. Search falls back to Apple. Direct feed lookup does not require an account. |
| `ITUNES_SEARCH_URL` | Defaults to the Apple search endpoint. Tests substitute a local fixture. |
| `PODLIST_DURATION_PROBES` | Set to `0` to prevent background requests to audio hosts for missing episode lengths. Enabled by default. |

Use the same HTTPS origin for clients throughout a server switch. Preserve Host and supply `X-Forwarded-Proto: https`. Forward WebSocket upgrades, Range, conditional requests and response streaming. Only enable owner claims behind a trusted Tailscale Serve boundary that strips untrusted identity headers and supplies the authenticated `Tailscale-User-Login`. Anyone able to connect directly to loopback can supply proxy headers. Leave the owner setting unset on a shared or untrusted host. Sharing refuses to change a public Funnel or an occupied port. Run as an unprivileged service user, restrict the data directory to that user, and limit outbound connectivity to destinations appropriate for the library. Paired clients can submit feed URLs and import media metadata.

### State and operation

Use exactly one running server per library. A file lock prevents a second Rust process from starting on the same path. Node does not take that lock. SQLite WAL with full synchronization, foreign keys, migration history checks and transactional schema upgrades are enabled. Per-push acknowledgements follow a single commit of the expanded operation log, settings, playlists, entries, episode state, views, rules and subscription overrides. Failed writes retain the last committed snapshot. Startup loads the durable projections. It rejects unknown migration histories and incomplete settings with a nonempty log. Do not truncate the log, remove sidecars or replace database files under a running service.

Catalogue pages, which a new Device reads all of, have read-only connections of their own. Full pages take turns on them, at most three at once and no more than the machine has processors. A page with few changes needs no turn, so a Device that is nearly up to date doesn't wait for one that is reading everything. The rows are read in the order they are stored in, and the operating system is told where in the file they are before SQLite asks for them. Each page still comes from one snapshot, in the same order as before. Pages and State are written, hashed and compressed on the thread that read them, with zstd at level 3 or gzip at level 1 where the client takes either as gladly as any other encoding. See [the first sync notes](bench/README.md#first-sync-without-the-shared-connection). Signed page continuations bind the query, size, cursors and relative date window. A restart changes the signing key. Restart paging on an invalid continuation or changed read. HTTP ETags are opaque, and may change on a server switch. `POST /api/reads/filter` and `/api/reads/search` also accept an `offset` in place of a continuation, an extension the Node server lacks. The response repeats `offset`, which is how a client tells the two apart, and includes `total` and `cursors`. Compare cursors between pages to notice a change. These reads use their own read-only connection, at most four at a time, and answer 503 `ReadTimedOut` after eight seconds. A search for a very common word in a million Episodes can reach that limit from a cold disk. WebSocket announcements coalesce changes during background sweeps while user edits publish promptly. A reconnect can recover using durable state and catalogue cursors.

Polling runs at startup and every 30 minutes after the previous sweep, checks the library interval and per-feed backoff, and uses up to five parallel feed requests per sweep. Feed previews and directory searches cache successful responses for five minutes. Refreshes revalidate against upstream. The server accepts compressed JSON, limits decoded reads to 64 KiB, general API bodies to 16 MiB and access requests to 4 KiB. A proxy should also enforce connection, header and idle limits. Request logs use route patterns without credentials, request bodies or query strings. SIGTERM and Ctrl-C initiate graceful shutdown with a ten-second limit.

### Missing episode lengths

If a subscribed feed omits the duration or reports zero, a background worker checks episodes published in the past week, the latest episode of each subscription and episodes in playlists. It runs at startup, wakes on feed changes and playlist additions, and rechecks every 30 minutes when idle. Importing an archive does not trigger a request for every old episode.

Audio hosts can see these requests **before playback**. The server contacts public HTTP(S) hosts on standard ports and requests up to three 16 KiB ranges per episode. It skips large ID3 tags, reads MP3 frame counts or M4A movie headers, and estimates constant-bitrate MP3 lengths from the byte count only when frame samples at both ends agree. Unsupported formats and unusable range responses leave the duration unknown. The worker handles one episode at a time with a 12-second timeout and a five-second gap. Failed attempts are deferred for a day or until the server restarts.

Successful lengths persist in the catalogue and sync through the ordinary episode update. A positive feed duration takes precedence. An unchanged audio URL retains the last known length across refreshes. A changed URL without a new length requires a fresh measurement. No playback, listening history, download or chapter action is triggered.

## Backup, restore and recovery

With `BACKUP_DIR` set, the server takes a consistent SQLite copy at startup and after each day, verifies it before publication and rotates timestamped PodList copies in that directory. Allocate disk for the database, WAL, a full temporary copy and retained backups. Use a private directory on a filesystem supporting hard links. Monitor stderr and the newest successful backup. Keep an independent off-host copy according to the installation's retention policy.

The following commands use names for a **new** backup and a **new** restore destination. Set the variables to operator-selected absolute paths. Both copy commands refuse existing destinations and related sidecars. The library source may be online for backup.

```sh
bin=packages/server-rust/target/release/podlist-server
"$bin" backup "$DATABASE_PATH" "$new_backup"
"$bin" verify "$new_backup"
"$bin" restore "$new_backup" "$new_library"
"$bin" verify "$new_library"
```

Library backups exclude device credentials, setup codes, management tickets and artwork. A restored path initially requires fresh pairing. Stop the service before redirecting it to the new path. Keep the old directory intact for recovery. Preserve current credentials for a normal in-place binary switch by keeping the original `DATABASE_PATH` and its `.access` database together. Never restore stale access records over later revocations. For emergency recovery after loss of every administrator, stop both server implementations, ensure `DATABASE_PATH` points to the intended library, then run `"$bin" --revoke-all` with that variable exported as the service user. This explicitly invalidates every device, invitation and recovery code and issues a fresh setup file.

Older Rust releases could accept invalid listening days. Before switching servers, run
`sqlite3 -readonly -nullvalue snapshot "$new_backup" < packages/server-rust/qualify/listening-days.sql`
from the repository root. A clean backup prints nothing. Each result identifies an operation sequence
or the snapshot with an unreadable day. Preserve the backup and investigate those rows before switching.
Only the listening device knows the local day.

## Release and rollback

For routine releases use [deploy/deploy](../../deploy/README.md#deploy-from-the-mac).
The following manual steps apply when changing engines.

After the first `FinishEntry` operation, both the active server and the rollback build must support protocol 14. A matching SQLite schema alone cannot guarantee correct replay. A v13 client can read the existing log until it encounters this operation, then sync pauses for an update. History still shows 500 finishes. Rewind can use additional finishes from the 30-day window. Upgrading cannot reconstruct records already lost to the old cap.

1. Prepare a separate release directory with the executable under `bin/`, the built web app, `packages/server/devices` and `release.env`. Use `deploy/build-server` for the Debian amd64 target, or `make -C packages/server-rust stage DESTDIR="$new_release"` on a compatible Linux builder. Keep the working Node release and its dependencies available.
2. Verify a backup and rehearse both server versions against a disposable copy with isolated credentials and private networking. Confirm that both builds support the same migrations. Use a maintenance window and stop the current service before switching. Keep the original data location and access store intact.
3. For the existing systemd unit, point the release symlink at the prepared release, install [podlist-rust.conf](podlist-rust.conf) as `/etc/systemd/system/podlist.service.d/50-rust.conf`, reload systemd and start the unit. The drop-in changes the executable and umask. Routine deployments verify the configured executable and leave the override in place.
4. Check the expected release and protocol at loopback health, then confirm a previously paired device can pull, write, reconnect and play a range. Confirm a revoked credential still fails. Check backup and feed logs before admitting normal traffic.
5. To roll back the executable, stop the service, remove only the Rust drop-in, point the symlink back to a compatible Node release, reload systemd, start it and repeat the checks. Keep the current database to retain edits and revocations. If schema history differs or integrity checks fail, keep the service stopped and rehearse recovery into a separate path before making a data recovery decision.

## Development and validation

```sh
make -C packages/server-rust check
make -C packages/server-rust test
make -C packages/server-rust changing
pnpm --filter @podlist/server... install --frozen-lockfile
make -C packages/server-rust compatibility
```

The first two targets use Rust alone. `changing` needs only Node 26 besides: it makes first syncs while feeds, Subscriptions and State change on a server of its own, kills some of them, and compares each Library with one synced afterwards. It prints a seed, and `node tests/changing.mjs` repeats a run or makes longer ones. The compatibility target also needs Node 26 and pnpm 12.18.0, and exercises both real entry points on ephemeral loopback ports with temporary databases and test-only upstreams. It includes the native sync transport, the web Transport and LibraryClient modules using their pre-WASM fallback, and the core protocol vectors. The web test supplies browser cookie and Origin handling in Node. The sharing test uses a stub executable in a private PATH. It makes no Tailscale changes.

When the TypeScript contract changes, run `make -C packages/server-rust contracts` and inspect the three generated JSON files. The generator extracts Effect JSON Schemas, OpenAPI, and ordered SQL from the domain and server modules. The compatibility gate checks for drift. Keep data backfills, custom validation, protocol version boundaries and the Rust core in sync with the corresponding TypeScript changes. Review migration logic manually when it starts depending on SQL results.

See [measurement notes and raw samples](bench/README.md).

## Pre-rollout qualification

Run these on a disposable Linux machine with synthetic data only. The proxy and rehearsal scripts change machine-wide state. The rehearsal refuses to run over an existing installation.

```sh
pnpm --dir packages/web build && pnpm --dir packages/web exec playwright install --with-deps chromium
node packages/server-rust/tests/browser.mjs --switch
packages/server-rust/qualify/https-proxy.sh start      # Caddy on 127.0.0.1:443, throwaway CA
node packages/server-rust/tests/browser.mjs --switch --origin https://podlist.qual.test \
  --port 8787 --spki "$(cat ~/podlist-qual-tls/spki)"
NODE_EXTRA_CA_CERTS=~/podlist-qual-tls/ca.crt QUAL_DISPOSABLE=1 \
  packages/server-rust/qualify/systemd-rehearsal.sh "$PWD" "$NODE_HOME"
packages/server-rust/qualify/directory.sh              # one real Apple search and feed read
PODLIST_QUAL_ORIGIN=https://podlist.qual.test PODLIST_QUAL_PORT=8787 \
  cargo test --locked --manifest-path packages/server-rust/Cargo.toml --test native rust_native_through_https_proxy -- --ignored
packages/server-rust/qualify/https-proxy.sh stop
```

- [tests/playing.rs](tests/playing.rs) runs two and three clients of the shared library against this server over real sockets: a move with its exact place, control, a Device that doesn't answer within 3 seconds, pressing Play together, playing apart and reconnecting, a server restart, a revoked Device, a version 12 client beside version 13, and who may open the live connection.
- [tests/browser.mjs](tests/browser.mjs) drives the built web app and its WASM core in headless Chromium against the Rust entry point. It covers setup-code pairing with an HttpOnly cookie, directory search and subscription from the browser origin, a star edit from the app UI, conditional GET, audio Range, an invitation link, a live WebSocket announcement and revocation. Revocation must close the open socket, refuse HTTP and WebSocket, and reject invitation replay. `--switch` then runs Node and Rust again on the same library and access store with the same browser profile. With `--origin` the same checks go through the HTTPS proxy, with `__Host-` cookies and `wss:`.
- [qualify/systemd-rehearsal.sh](qualify/systemd-rehearsal.sh) installs the real `deploy/podlist.service` with two staged releases. It pairs bearer devices on Node with [qualify/probe.mjs](qualify/probe.mjs), redeeming invitations through the proxy origin they are bound to. It then switches to Rust with [podlist-rust.conf](podlist-rust.conf) and checks that credentials, library, edits, Range, live updates and revocations carry over, that startup backups verify, and that a second Rust process is refused. It kills Rust with SIGKILL after an acknowledged write and checks the systemd restart. It rolls back to Node and checks that Node reads Rust's edits and revocations. It restores the newest backup into a separate path, which requires fresh pairing, and runs `--revoke-all`. Finally it removes the user, unit, releases and data.

On 21 December 2026 these ran on an isolated small Boat VM: Ubuntu 24.04 x86-64, Node 26.15.1, Rust 1.97.1, Playwright's Chromium and Caddy. Both browser runs passed 10 of 10 checks on the final build. The [systemd rehearsal](qualify/rehearsal-2026-12-21.log) passed every step on the prefetch build, before the final change to the lock error message. `make compatibility` passed on the final build: 64 matched differential responses covering all 26 operation tags, native transports, conformance and sync vectors, web layers, and upgrade, crash, rollback and restore. The [directory check](qualify/browser-2026-12-21.log) returned 28 Apple results and read one publisher feed through Rust. The VM was then deleted.

The native HTTPS test runs both engines one at a time through the same proxy. It requires a trusted system certificate. With the disposable Linux CA installed, the core paired two devices, synchronized a write and received a live update on both engines. Removing the CA caused pairing to fail with UnknownIssuer. Android HTTP still uses bundled roots until the host provides the platform verifier's Java initialization.

### Private service and client checks

Use [the qualification driver](qualify/tailnet.mjs) exclusively with fresh synthetic data. Never supply real credentials. Use a dedicated test node named `podlist-rust-test`, the test node's own HTTPS origin, `PODLIST_RELEASE=qual-rust`, and a verified test owner. Bind to loopback, enable Serve only on this node and leave Funnel disabled. Use the synthetic RSS and Range fixture from the systemd rehearsal on its loopback port 8099. The private state directory contains credentials and must be deleted after teardown.

```sh
umask 077
q=packages/server-rust/qualify/tailnet.mjs
state=$(mktemp -d)
node "$q" claim "$origin" "$state"
node "$q" seed "$origin" "$state"
node "$q" soak "$origin" "$state" 200
```

The run checks each acknowledged edit from a second credential, conditional reads, byte ranges and the current cursor on a fresh secure WebSocket. It resolves the peer once at startup for both protocols and keeps certificate and hostname verification enabled. A reconnect through normal DNS and a sustained run with one lookup exercise different failure modes. Funnel refusal is tested using a simulated Serve response in the compatibility suite. Never enable public access for that check. To stop sharing on the disposable server, use `node "$q" off "$origin" "$state"` and verify the mapping is absent from the node. Recovery requires local operator access.

For a loopback-only native test, start the Rust binary with an empty private working directory, `DATABASE_PATH="$state/synthetic.db"`, `PODLIST_RELEASE=qual-rust` and an unused loopback port. Set `origin` to that HTTP origin and run `node "$q" local "$origin" "$state"` instead of claim and seed.

- **GPUI**. Build with `sh apps/gpui/build.sh --test`. In a fresh private profile under the state directory, create `profile/invite` with `node "$q" invite "$origin" "$state" profile/invite`. Launch the test executable with `GPUI_CHECK=qualify` and `PODLIST_UI_DATA_DIRECTORY="$state/profile"`. Concurrently run `node "$q" confirm "$origin" "$state" "GPUI qualification"`. It observes the new Playlist, creates the peer edit and lets the client confirm receipt. Use a fresh library per run.
- **Apple**. Copy the [test project template](qualify/AppleCheck) into `packages/server-rust/target/AppleCheck`. It links the app's PodListData and native libraries. Build the Apple FFI libraries first. Generate a fresh invitation for each target with `node "$q" invite "$origin" "$state" NAME`. Copy that file to `Tests/invitation.txt` inside the temporary project and run `xcodegen generate` there. Use `xcodebuild test` with scheme Mac or Mobile and the appropriate destination. The test pairs, checks the catalogue and a remote write, logs out and checks for 401. It refuses pre-existing Keychain items. Keep all test products private, including DerivedData, because they contain the short-lived invitation.

Test credentials, deployment approvals and production data stay outside the repository. A passing local test does not establish remote client reachability or long-running reliability.

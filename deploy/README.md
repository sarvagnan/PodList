# Deploying PodList

PodList runs in its own Incus container, `podlist`, on an IncusOS host. Rust serves the API and
the built web app on `127.0.0.1:8787`; Tailscale Serve publishes it over HTTPS at
`https://podlist.<your-tailnet>.ts.net`, reachable only on the tailnet. Each client must also [pair](../docs/adr/0016-device-pairing.md).

| Where | What |
|---|---|
| `/srv/podlist` | The `podlist-data` volume: `podlist.db`, daily `backups/` (newest 14 kept), `artwork/` cache |
| `/opt/podlist/releases/<commit>` | Immutable release directories. Rust releases include `bin/podlist-server`. `current` points at the running release. |
| `/opt/node` | Node 26.13.0 and pnpm 12.18.0 for fallback releases |
| `/etc/podlist/env` | Optional settings (`env.example`), readable only by root |
| `podlist.service` | Base unit from `deploy/podlist.service` with the Rust override at `/etc/systemd/system/podlist.service.d/50-rust.conf` |

## Set up access

The first pairing release locks existing installations. Upgrade clients and
pair each one again. Local Libraries and queued edits stay on the devices.

For a trusted, dedicated Tailscale Serve host, set `PODLIST_ORIGIN` to the exact
HTTPS origin without a trailing slash and `PODLIST_TAILSCALE_OWNER` to the
owner login reported by Tailscale. Supply both to the deploy command. The
release environment retains these identifiers across deploys. They are readable
by local users. To switch to setup-code enrollment, supply only the origin.
Only enable login-based setup when Serve is the sole proxy and local processes
are trusted. Verify the Serve route to 127.0.0.1:8787 and keep Funnel off.

Open `/devices` from the owner's signed-in Tailscale device and click **Set up
this server**. Otherwise use the one-time code from
`/srv/podlist/podlist.db.access.setup` through a private console. Save a recovery
code offline, then create a fresh invitation for each client. On Android use **Scan QR code** in PodList to pair the app. A scan with the
regular Camera app pairs the browser.

Keep the access database (`podlist.db.access`) private. Daily Library backups
exclude it. Restoring only a Library on a new installation requires fresh
pairing. With no administrator or recovery code, stop the service, run
`DATABASE_PATH=/srv/podlist/podlist.db /opt/podlist/current/bin/podlist-server --revoke-all`
as the service user from the release directory, then restart. This invalidates
all paired devices and issues a new setup code. Do not roll back to a release
without pairing while the server is reachable.

The Devices page reports Tailscale Serve status when the service can read it.
Sharing changes require explicit `PODLIST_MANAGE_TAILSCALE=1` and Tailscale
operator permissions. Leave management disabled on managed installations.
Disabling sharing remotely can require console access to restore it.

## Deploy from the Mac

Say where to deploy, once, in `deploy/deploy.local` (git ignores it), using the deploy
login created below:

```sh
PODLIST_HOST=<deploy-user>@podlist
```

or set `PODLIST_HOST` in the environment. Then:

```fish
deploy/deploy
```

Use a clean checkout, Node and pnpm, Rust with Clippy and rustfmt, Make, rsync
and a local Docker Buildx builder. The production guest runs Debian on amd64.
Use `deploy/test-activate` from the repository root to rehearse in isolation.
It builds the committed Linux binary and runs it in a container without external
networking. The test substitutes the service manager and exercises rejection,
restart, rollback, retry and release retention. It never connects to the deploy host.

1. The script checks the web workspace, builds the web app and runs the Rust
   checks and protocol compatibility suite. `deploy/build-server` builds the
   locked Linux amd64 binary from archived Git sources, including on Apple Silicon.
2. The effective systemd command must match the requested engine. The default
   is Rust. Set `PODLIST_ENGINE=node` only on a host already configured for
   Node. The deploy user cannot change systemd overrides.
3. The upload goes into a new staging directory. The remote activation script
   checks the active release again under a lock, verifies the executable digest,
   sets execute permission and checks the Linux loader. It refuses to overwrite
   existing releases. Node deployments install dependencies with pnpm instead.
4. Activation switches the symlink and restarts the service. It checks the
   release, its protocol version, rejection of unpaired cursor requests and the Devices
   page. Failed restarts or checks trigger a switch back to the previous release
   and another health check. First installation has no previous release.
5. Retention keeps the five newest releases plus the active release, immediate
   predecessor and pinned Node fallback `285e263207bc`. The data volume
   stays in place. Verify a recent backup and migration compatibility before
   deploying schema changes.

### Rollback

For a compatible release of the same engine, atomically replace `current`
with a symlink to that release and restart the service. For a manual return to
Node, an administrator must stop the service, remove only `50-rust.conf`,
switch `current` to the compatible Node release, run `systemctl daemon-reload`
and start the service. Confirm the release at `/api/health`, a 401 for an
unpaired `/api/live/cursors`, and sync from an existing paired device. Keep
the same Library and access databases so edits and revocations survive.
For the initial engine switch, follow the [Rust release guide](../packages/server-rust/README.md#release-and-rollback).

Deploys log in over Tailscale SSH as the deploy user. Through
`/etc/sudoers.d/podlist-deploy`, that user may run exactly two commands as root:
restart the service, and read its last 20 log lines.

## How the container was set up

From the Mac (first done on 2026-11-07):

```fish
incus storage volume create incusos:local podlist-data
incus launch images:debian/13 incusos:podlist -c boot.autostart=true -c limits.memory=1GiB
incus storage volume attach incusos:local podlist-data podlist podlist-data /srv/podlist
```

Inside the container:

- Debian packages `curl ca-certificates rsync sudo python3 util-linux unattended-upgrades xz-utils`;
  Tailscale from its install script; the timezone set to your own.
- Node 26.13.0 from nodejs.org, checked against `SHASUMS256.txt`, unpacked in
  `/opt/node-v26.13.0-linux-x64` with `/opt/node` pointing at it. pnpm was installed with
  `npm install -g pnpm@12.18.0`.
- The users `podlist` (system, runs the service) and `<deploy-user>` (UID 1000, the deploy
  login, owns `/opt/podlist`). There's also the sudo rule above.
- `deploy/podlist.service` pushed to `/etc/systemd/system/` and enabled.
  For Rust install `packages/server-rust/podlist-rust.conf` as
  `/etc/systemd/system/podlist.service.d/50-rust.conf` and reload systemd.

Join Tailscale and publish with Serve:

```fish
incus exec incusos:podlist -- tailscale up --hostname=podlist --ssh
incus exec incusos:podlist -- tailscale serve --bg http://127.0.0.1:8787
ssh -o StrictHostKeyChecking=accept-new <deploy-user>@podlist true
```

Open the link `tailscale up` prints and approve the machine, then in the admin console
choose **Disable key expiry** for `podlist`. The first SSH login prints a link for
Tailscale's SSH check; open it once.

Snapshots and nightly updates (the update drop-ins are `apt-daily-upgrade-night.conf`, which
moves the apt upgrade timer to night, and `52unattended-upgrades-tailscale`, which lets
unattended-upgrades update Tailscale; keep them wherever you keep container setup):

```fish
incus storage volume set incusos:local podlist-data snapshots.schedule=@daily snapshots.expiry=14d
cd <your container-updates folder>
incus exec incusos:podlist -- mkdir -p /etc/systemd/system/apt-daily-upgrade.timer.d
incus file push --mode 0644 apt-daily-upgrade-night.conf incusos:podlist/etc/systemd/system/apt-daily-upgrade.timer.d/night.conf
incus file push --mode 0644 52unattended-upgrades-tailscale incusos:podlist/etc/apt/apt.conf.d/
incus exec incusos:podlist -- systemctl daemon-reload
```

Node is pinned and updated by hand: unpack the new version beside the old one, point
`/opt/node` at it, reinstall pnpm, and deploy. Debian and Tailscale update nightly at about
04:00 local time.

## Restoring the database

Stop the service, copy a backup over the database, and start it again:

```fish
incus exec incusos:podlist -- sh -c 'systemctl stop podlist && cp /srv/podlist/backups/<file> /srv/podlist/podlist.db && chown podlist:podlist /srv/podlist/podlist.db && systemctl start podlist'
```

The volume's daily snapshots are the second line of defence:
`incus storage volume snapshot list incusos:local podlist-data`.

## Mac app

`pnpm desktop:install` (from the repo root, on the Mac) pulls `main` and installs
dependencies. It builds the web app and `PodList.app` (unsigned, for this Mac) with its
own copy of the web app inside, and copies it into `/Applications`. Quit PodList first if
it's open. Run it again after pulling UI changes: the Mac app doesn't load the UI from
the server.

On first launch it asks for the server address
(`podlist.<your-tailnet>.ts.net`) and checks that it answers. PodList › Change Server…
switches later, and each server keeps its own Library on the Mac.
`pnpm --filter @podlist/desktop build:app` builds into `packages/desktop/out/` without
installing.

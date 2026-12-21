#!/usr/bin/env bash
# Service cutover, crash recovery, backup/restore and rollback rehearsal for the optional
# Rust server, using the real deploy/podlist.service and podlist-rust.conf.
# DISPOSABLE LINUX MACHINE ONLY: it creates the podlist user, /opt/podlist, /opt/node,
# /srv/podlist and the podlist unit, and removes them at the end. Synthetic data only.
#
#   NODE_EXTRA_CA_CERTS=~/podlist-qual-tls/ca.crt QUAL_DISPOSABLE=1 \
#     qualify/systemd-rehearsal.sh REPO NODE_DIR
#
# REPO is a checkout with pnpm dependencies installed, the web app built and
# `make -C packages/server-rust build` done. NODE_DIR is a Node 26 installation.
# Run qualify/https-proxy.sh start first and export NODE_EXTRA_CA_CERTS with its CA:
# invitations are redeemed and probes also run through https://podlist.qual.test.
set -euo pipefail
test "${QUAL_DISPOSABLE:-}" = 1 || { echo "Set QUAL_DISPOSABLE=1 on a disposable machine" >&2; exit 2; }
repo=$(realpath "$1")
node_dir=$(realpath "$2")
for p in /srv/podlist /opt/podlist /opt/node /etc/systemd/system/podlist.service; do
  test ! -e "$p" || { echo "$p exists; refusing" >&2; exit 1; }
done
id podlist >/dev/null 2>&1 && { echo "user podlist exists; refusing" >&2; exit 1; }
origin=https://podlist.qual.test
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
log() { printf '\n== %s\n' "$*"; }
pass() { printf 'PASS %s\n' "$*"; }
N="$node_dir/bin/node"
probe() { "$N" "$repo/packages/server-rust/qualify/probe.mjs" "$@"; }
base=http://127.0.0.1:8787
proxied() { curl -s -o /dev/null "$origin/" 2>/dev/null; }
health() {
  for _ in $(seq 200); do
    r=$(curl -fsS "$base/api/health" 2>/dev/null || true)
    if [ -n "$r" ] && echo "$r" | grep -q "\"release\":\"$1\""; then echo "$r"; return; fi
    sleep 0.25
  done
  echo "health did not report $1" >&2; sudo journalctl -u podlist -n 30 --no-pager >&2; exit 1
}
both() { # run a probe direct and, when a proxy is running, through HTTPS
  probe "$1" "$base" "${@:2}"
  if proxied; then probe "$1" "$origin" "${@:2}"; fi
}

proxied || { echo "Start qualify/https-proxy.sh first" >&2; exit 2; }
log "Stage two releases: Node r-node and Node+Rust r-rust"
sudo useradd --system --home /nonexistent --shell /usr/sbin/nologin podlist
sudo install -d -o podlist -g podlist -m 0700 /srv/podlist
sudo install -d -o "$USER" /opt/podlist /opt/podlist/releases
sudo cp -a "$node_dir" /opt/node
for r in r-node r-rust; do
  rsync -a --exclude .git --exclude target --exclude 'target-*' --exclude '/apps' --exclude '/spikes' --exclude '/podlist-grading' \
    "$repo/" "/opt/podlist/releases/$r/"
  printf 'PODLIST_RELEASE=%s\nPODLIST_ORIGIN=%s\n' "$r" "$origin" > "/opt/podlist/releases/$r/release.env"
done
make -s -C "$repo/packages/server-rust" stage DESTDIR=/opt/podlist/releases/r-rust
test -x /opt/podlist/releases/r-rust/bin/podlist-server
ln -sfn /opt/podlist/releases/r-node /opt/podlist/current
sudo install -m 0644 "$repo/deploy/podlist.service" /etc/systemd/system/podlist.service
sudo systemctl daemon-reload

log "Synthetic feed upstream with Range support"
mkdir "$work/feed"
printf 'abcdef' > "$work/feed/audio.mp3"
cat > "$work/feed/rss.xml" <<RSS
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>
<title>Rehearsal fixture</title><link>http://127.0.0.1:8099/</link><description>Synthetic</description>
<item><guid>q1</guid><title>Qualification episode</title><description>Notes</description>
<pubDate>Fri, 01 May 2026 12:00:00 GMT</pubDate><itunes:duration>123</itunes:duration>
<enclosure url="http://127.0.0.1:8099/audio.mp3" type="audio/mpeg" length="6"/></item>
<item><guid>q2</guid><title>Second qualification episode</title><description>Notes</description>
<pubDate>Sat, 02 May 2026 12:00:00 GMT</pubDate>
<enclosure url="http://127.0.0.1:8099/audio.mp3" type="audio/mpeg" length="6"/></item>
</channel></rss>
RSS
setsid caddy file-server --listen 127.0.0.1:8099 --root "$work/feed" > "$work/feed.log" 2>&1 < /dev/null &
feed=$!
trap 'kill $feed 2>/dev/null; rm -rf "$work"' EXIT
sleep 1

log "Node service: pair, invite, subscribe, edit"
sudo systemctl start podlist
health r-node
setup=$(sudo cat /srv/podlist/podlist.db.access.setup)
admin=$(probe pair "$base" "$setup" "Rehearsal admin")
A=$(echo "$admin" | jq -r .token)
# Invitations are bound to PODLIST_ORIGIN, so redeem them through the proxy.
pair_invited() { probe pair "$origin" "$(probe invite "$base" "$A" | jq -r .link)" "$1"; }
B=$(pair_invited "Revoked on Node"); B_ID=$(echo "$B" | jq -r .id); B=$(echo "$B" | jq -r .token)
C=$(pair_invited "Revoked on Rust"); C_ID=$(echo "$C" | jq -r .id); C=$(echo "$C" | jq -r .token)
probe subscribe "$base" "$A" http://127.0.0.1:8099/rss.xml
probe star "$base" "$A" rehearsal-a true 1
both check "$A" true
probe revoke "$base" "$A" "$B_ID"
both denied "$B"
pass "Node service pairs native devices, edits, Range, live socket, revocation"
test -n "$(sudo find /srv/podlist/backups -name 'podlist-*.db' 2>/dev/null)"
pass "Node startup backup written"

log "Cutover to Rust: stop, switch symlink, install drop-in, start"
sudo systemctl stop podlist
ln -sfn /opt/podlist/releases/r-rust /opt/podlist/current
sudo install -d /etc/systemd/system/podlist.service.d
sudo install -m 0644 "$repo/packages/server-rust/podlist-rust.conf" /etc/systemd/system/podlist.service.d/50-rust.conf
sudo systemctl daemon-reload
sudo systemctl start podlist
health r-rust
pid=$(systemctl show -p MainPID --value podlist)
test "$(sudo readlink "/proc/$pid/exe")" = /opt/podlist/releases/r-rust/bin/podlist-server
both check "$A" true
both denied "$B"
probe star "$base" "$A" rehearsal-a false 2
probe check "$base" "$A" false
probe star "$base" "$A" rehearsal-a true 3 "Second qualification episode"
probe revoke "$base" "$A" "$C_ID"
both denied "$C"
pass "Rust keeps Node's credentials and library; edits, Range, live socket; revocation on Rust"
sudo -u podlist /opt/podlist/current/bin/podlist-server verify /srv/podlist/podlist.db
backups=$(sudo find /srv/podlist/backups -name 'podlist-*.db' | wc -l)
test "$backups" -ge 2
newest=$(sudo find /srv/podlist/backups -name 'podlist-*.db' | sort | tail -1)
sudo -u podlist /opt/podlist/current/bin/podlist-server verify "$newest"
pass "Rust startup backup written and verified ($backups backups)"
if sudo -u podlist env DATABASE_PATH=/srv/podlist/podlist.db PORT=8788 \
  /opt/podlist/current/bin/podlist-server > "$work/second.log" 2>&1; then
  echo "second server started on the same library" >&2; exit 1
fi
pass "a second Rust process on the same library is refused: $(tail -1 "$work/second.log")"

log "Crash recovery: SIGKILL right after an acknowledged write"
probe star "$base" "$A" rehearsal-a true 4
sudo kill -9 "$pid"
for _ in $(seq 80); do
  new=$(systemctl show -p MainPID --value podlist)
  [ "$new" != 0 ] && [ "$new" != "$pid" ] && break
  sleep 0.25
done
health r-rust
test "$(systemctl show -p NRestarts --value podlist)" -ge 1
both check "$A" true
probe check "$base" "$A" true "Second qualification episode"
sudo -u podlist /opt/podlist/current/bin/podlist-server verify /srv/podlist/podlist.db 2>&1 | tail -1 || true
pass "systemd restarted Rust after SIGKILL; acknowledged edits and revocations survived"

log "Rollback to Node: stop, remove drop-in, switch symlink, start"
sudo systemctl stop podlist
sudo rm /etc/systemd/system/podlist.service.d/50-rust.conf
sudo rmdir /etc/systemd/system/podlist.service.d
ln -sfn /opt/podlist/releases/r-node /opt/podlist/current
sudo systemctl daemon-reload
sudo systemctl start podlist
health r-node
both check "$A" true
probe check "$base" "$A" true "Second qualification episode"
both denied "$B"
both denied "$C"
probe star "$base" "$A" rehearsal-a false 5
probe check "$base" "$A" false
pass "Node reads Rust's edits and revocations after rollback and keeps writing"

log "Restore rehearsal into a separate path"
sudo systemctl stop podlist
restore=/srv/podlist/restore-rehearsal
sudo -u podlist install -d -m 0700 "$restore"
newest=$(sudo find /srv/podlist/backups -name 'podlist-*.db' | sort | tail -1)
sudo -u podlist /opt/podlist/releases/r-rust/bin/podlist-server restore "$newest" "$restore/library.db"
sudo -u podlist /opt/podlist/releases/r-rust/bin/podlist-server verify "$restore/library.db"
if sudo -u podlist /opt/podlist/releases/r-rust/bin/podlist-server restore "$newest" "$restore/library.db" 2>/dev/null; then
  echo "restore overwrote an existing destination" >&2; exit 1
fi
sudo -u podlist env HOST=127.0.0.1 PORT=8789 DATABASE_PATH="$restore/library.db" PODLIST_LOG=quiet \
  setsid /opt/podlist/releases/r-rust/bin/podlist-server > "$work/restored.log" 2>&1 < /dev/null &
for _ in $(seq 100); do curl -fsS http://127.0.0.1:8789/api/health >/dev/null 2>&1 && break; sleep 0.2; done
test "$(curl -s -o /dev/null -w '%{http_code}' -H "authorization: Bearer $A" http://127.0.0.1:8789/api/sync/pull?since=0)" = 401
R=$(probe pair http://127.0.0.1:8789 "$(sudo cat "$restore/library.db.access.setup")" "Restored admin" | jq -r .token)
probe check http://127.0.0.1:8789 "$R" true
sudo pkill -u podlist -x podlist-server  # the service is stopped; only the restored copy runs
sleep 1
pass "restore refuses to overwrite, verifies, needs fresh pairing and holds the backed-up library"

log "Emergency --revoke-all, then clean up"
sudo -u podlist env DATABASE_PATH=/srv/podlist/podlist.db /opt/podlist/releases/r-rust/bin/podlist-server --revoke-all
sudo systemctl start podlist
health r-node
both denied "$A"
sudo test -s /srv/podlist/podlist.db.access.setup
pass "--revoke-all invalidates every device on the shared access store; Node issues a fresh setup"
sudo systemctl stop podlist
sudo rm /etc/systemd/system/podlist.service
sudo systemctl daemon-reload
sudo rm -rf /srv/podlist /opt/podlist /opt/node
sudo userdel podlist
echo "Rehearsal complete"

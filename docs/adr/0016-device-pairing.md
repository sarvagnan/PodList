# Pair each client to a private PodList server

This supersedes the authorization decision in [ADR 0004](0004-tailnet-is-the-auth-boundary.md).
The Library remains single-user. A reachable URL, a sync Device id and a compatible
protocol version grant no access. Keep the network private even with pairing.

## First administrator

The production process binds to loopback by default. Before enrollment it serves
the Devices page, its assets, the public health check and limited access operations.
All Library routes, including artwork, streams and live sockets, require a session.
A new installation creates a random server ID and a private setup code beside the
Library. Open `/devices` to enter that code. It is removed after first use.

Alternatively the operator can configure the exact HTTPS origin and one Tailscale
login. This option assumes the host and all local processes are trusted, the
listener is bound to 127.0.0.1, and only Tailscale Serve proxies that origin.
The proxy must strip client-supplied identity headers and insert the verified
login. Do not forward arbitrary proxies to this listener. The matching owner
confirms setup in the browser. A second claim cannot reopen enrollment.
This option authorizes first setup only. See [deployment](../../deploy/README.md).

## Device access

Open **Settings → Server → Manage devices and server access** on an administrator browser. Create a separate link
for each app or browser. Standard access includes reading and changing the entire
Library. Only administrators manage devices, sharing, server name and recovery.
Invitations are bound to the intended origin, expire after five minutes and are
consumed transactionally. Cancel unused links. Anyone with the link can use it
before it expires. To pair Android, choose **Scan QR code** inside PodList, then verify the server
address and tap **Connect**. Using the phone’s regular Camera app instead opens
a browser. Each scan uses the same locally generated invitation format.

Paste the full link into Server Address on Mac, Android or Desktop. Mac and
Android also accept an address plus code. In an existing Mac connection use
the pairing field in Settings. On Android open the server connection screen.
Use Change Server in Electron. Connection drafts must never contain a secret.
The link carries an expected server ID and a code in the URL fragment. TLS
validates the endpoint. The ID guards against pairing to the wrong installation,
and is not a substitute for TLS. Check the hostname before using a link.

The client posts JSON to `/api/access`. Native pairing uses action `pair`,
`native: true`, a device name, the code and the expected serverId when known.
The reply contains a random token, id and serverId. Use an Authorization bearer
header only for the paired server. Clients protect tokens with Keychain,
Android Keystore or Electron safeStorage. Browsers use a host-only HttpOnly
SameSite=Strict cookie, Secure outside direct loopback. Browser writes require
the same origin. The public health endpoint reports the session state in
`X-PodList-Pairing`. A native administrator can open the shared management UI
using a ten-minute, access-only ticket. The ticket cannot read the Library.
Library sync and access credentials have separate lifetimes and storage.

Revocation denies future requests and closes tracked live and audio connections.
It cannot erase cached copies, downloaded audio or offline edits. Removing the
last administrator is blocked. Generate and store a recovery code offline before
losing access. Recovery revokes all devices and invitations. See the operator
guide for console recovery. A disposable demo uses a separate fixture entry point
restricted to loopback and temporary test data.

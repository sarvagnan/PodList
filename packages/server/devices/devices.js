const $ = (id) => document.getElementById(id)
const params = new URLSearchParams(location.hash.slice(1))
history.replaceState(null, "", "/devices")
// A pasted invitation can arrive while this document is already open.
window.addEventListener("hashchange", () => {
  if (location.hash) location.reload()
})
const panel = params.get("manage")
const api = async (action, fields = {}) => {
  const response = await fetch("/api/access", {
    method: "POST",
    cache: "no-store",
    credentials: panel ? "omit" : "same-origin",
    headers: {
      "Content-Type": "application/json",
      ...(panel ? { Authorization: "Bearer " + panel } : {})
    },
    body: JSON.stringify({ action, ...fields })
  })
  const data = await response.json()
  if (!response.ok) throw new Error(data.error || "Cannot reach PodList.")
  return data
}
let state,
  invite,
  recover = false,
  working = false
async function run(task) {
  if (working) return
  working = true
  $("error").hidden = true
  try {
    await task()
  } catch (error) {
    $("error").textContent = error.message
    $("error").hidden = false
  } finally {
    working = false
  }
}
const on = (id, task) =>
  $(id).addEventListener($(id).tagName === "FORM" ? "submit" : "click", (event) => {
    event.preventDefault()
    void run(task)
  })
const button = (title, task) => {
  const el = document.createElement("button")
  el.textContent = title
  el.onclick = () => void run(task)
  return el
}
function row(title, description, ...buttons) {
  const line = document.createElement("div"),
    info = document.createElement("div"),
    name = document.createElement("strong"),
    detail = document.createElement("small")
  name.textContent = title
  detail.textContent = description
  info.append(name, detail)
  line.className = "row"
  line.append(info, ...buttons)
  return line
}
function clock() {
  if (!invite) return
  const left = Math.ceil((invite.expires - Date.now()) / 1000)
  if (left <= 0) {
    clearInvite()
    return
  }
  $("expiry").textContent =
    "One use · Expires in " + Math.floor(left / 60) + ":" + String(left % 60).padStart(2, "0")
}
function clearInvite() {
  invite = null
  $("link").value = ""
  $("qr").removeAttribute("src")
  $("pairCode").textContent = ""
  $("share").hidden = true
  $("invite").hidden = false
}
function showEntry() {
  const claim = !state.claimed && state.canClaim && !recover
  $("title").textContent = recover
    ? "Recover your Library"
    : !state.claimed
      ? "Set up PodList"
      : "Pair this device"
  $("status").textContent = recover
    ? "Use your saved recovery code. All existing devices will lose access."
    : claim
      ? "Your Tailscale identity matches the configured owner. Set up this browser as the first administrator."
      : !state.claimed
        ? "Enter the private setup code from the server console to become the first administrator."
        : "On an administrator device, open Settings → Devices and create a pairing link."
  $("credentials").hidden = claim
  $("code").required = !claim
  $("codeLabel").textContent = recover
    ? "Recovery code"
    : !state.claimed
      ? "Setup code"
      : "Pairing code or link"
  $("submit").textContent = recover
    ? "Recover and revoke all devices"
    : !state.claimed
      ? "Set up this server"
      : "Pair this device"
  $("recover").textContent = recover ? "Back to pairing" : "Use a recovery code"
  $("recover").hidden = !state.claimed
  $("entry").hidden = false
}
async function change(action, values = {}) {
  await api(action, values)
  await refresh()
}
async function refresh() {
  state = await api("status")
  $("location").textContent = state.name + " · " + location.origin
  $("library").hidden = !!panel || !state.device
  $("management").hidden = !state.device?.admin
  $("entry").hidden = true
  $("logout").hidden = !!panel || !state.device
  if (!state.device) {
    clearInvite()
    if (panel) {
      $("status").textContent = "Access expired. Reopen Devices from the app."
      return
    }
    showEntry()
    return
  }
  $("title").textContent = "Devices"
  $("status").textContent =
    state.device.name + " · " + (state.device.admin ? "Administrator" : "Standard access")
  if (!state.device.admin) {
    clearInvite()
    return
  }
  if (invite && !state.invitations.some((item) => item.id === invite.id)) clearInvite()
  $("devices").replaceChildren(
    ...state.devices.map(({ id, name, admin, seen }) => {
      const self = id === state.device.id
      return row(
        name + (self ? " (this device)" : ""),
        (admin ? "Administrator" : "Standard") + " · " + new Date(seen).toLocaleString(),
        button(admin ? "Make standard" : "Make admin", async () => {
          if (confirm("Change access for " + name + "?"))
            await change("role", { id, admin: !admin })
        }),
        button("Revoke", async () => {
          if (confirm("Remove " + name + " from this server? Its local files will remain."))
            await change("revoke", { id })
        })
      )
    })
  )
  $("pending").hidden = !state.invitations.length
  $("invites").replaceChildren(
    ...state.invitations.map((item) =>
      row(
        item.admin ? "Administrator" : "Standard",
        "Expires " + new Date(item.expires).toLocaleTimeString(),
        button("Cancel", () => change("cancel", { id: item.id }))
      )
    )
  )
  if (document.activeElement !== $("server")) $("server").value = state.name
  $("identity").textContent = "Server ID · " + state.serverId
  $("network").textContent =
    (location.protocol === "https:" ? "HTTPS" : "Local HTTP") +
    " · Tailscale · " +
    state.sharing.state
  $("sharing").hidden = !state.sharing.canChange
  $("sharing").textContent =
    state.sharing.state === "Off" ? "Enable Tailscale sharing" : "Disable Tailscale sharing"
}
$("name").value = /Android/.test(navigator.userAgent)
  ? "Android browser"
  : /Macintosh/.test(navigator.userAgent)
    ? "Mac browser"
    : "Web browser"
$("code").value = params.get("pair") || ""
on("recover", async () => {
  recover = !recover
  $("code").value = ""
  showEntry()
})
on("join", async () => {
  const claim = !state.claimed && state.canClaim && !recover
  if (recover && !confirm("Revoke all devices and reset access?")) return
  let code = $("code").value.trim(),
    serverId = params.get("server")
  if (code.includes("://")) {
    const link = new URL(code)
    if (link.origin !== location.origin || link.pathname !== "/devices")
      throw new Error("This link belongs to another server.")
    const hash = new URLSearchParams(link.hash.slice(1))
    code = hash.get("pair")
    serverId = hash.get("server")
  }
  await api(recover ? "recover" : claim ? "claim" : "pair", {
    name: $("name").value,
    code,
    serverId,
    confirm: recover
  })
  $("code").value = ""
  location.replace("/")
})
on("invite", async () => {
  invite = await api("invite", { admin: $("role").value === "admin" })
  $("qr").src = invite.qr
  $("pairCode").textContent = invite.code
  $("link").value = invite.link
  $("share").hidden = false
  $("invite").hidden = true
  clock()
  await refresh()
})
on("cancel", () => change("cancel", { id: invite.id }))
on("copy", async () => {
  await navigator.clipboard.writeText($("link").value)
  $("copy").textContent = "Copied"
  setTimeout(() => ($("copy").textContent = "Copy link"), 2000)
})
on("rename", () => change("rename", { name: $("server").value }))
on("logout", async () => {
  if (confirm("Revoke this device?")) {
    await api("logout")
    location.reload()
  }
})
on("sharing", async () => {
  const enable = state.sharing.state === "Off"
  if (enable || confirm("This will disconnect devices using Tailscale. Continue?"))
    await change("sharing", { enable })
})
on("generate", async () => {
  if (confirm("Replace any previous recovery code? Store the new one offline."))
    $("recovery").textContent = (await api("recovery")).code
})
setInterval(clock, 1000)
setInterval(() => {
  if (!document.hidden && state?.device) void run(refresh)
}, 15000)
void run(refresh)

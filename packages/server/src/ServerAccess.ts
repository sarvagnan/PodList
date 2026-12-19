import { randomBytes } from "node:crypto"
import { readFileSync } from "node:fs"
import type { Socket } from "node:net"
import { NodeHttpServerRequest } from "@effect/platform-node"
import { HttpEffect } from "effect/http"
import { ByteSize, Effect } from "effect"
import { HttpIncomingMessage, HttpServerRequest, HttpServerResponse as Response } from "effect/http"
import qrcode from "qrcode-generator"
import { AccessError, AccessStore } from "./AccessStore.ts"
import { wireCompressionMiddleware } from "./Compression.ts"
import { Sharing } from "./Sharing.ts"

const text = (v: unknown) => (typeof v === "string" ? v : "")
const file = (name: string) => readFileSync(new URL("../devices/" + name, import.meta.url), "utf8")
const privateHeaders = {
  "cache-control": "no-store",
  "referrer-policy": "no-referrer",
  "x-content-type-options": "nosniff",
  "content-security-policy":
    "default-src 'none'; frame-ancestors 'none'; script-src 'self'; style-src 'self'; img-src data:; connect-src 'self'; form-action 'self'; base-uri 'none'"
}
const json = (data: unknown, status = 200) =>
  Response.jsonUnsafe(data, { status, headers: privateHeaders })
const loopback = (host: string) => ["127.0.0.1", "localhost", "[::1]"].includes(host)
type Options = {
  databasePath: string
  host: string
  port: number
  publicOrigin?: string | undefined
  owner?: string | undefined
  manage?: boolean | undefined
}
type Panel = { id: string; expires: number; origin: string }

export function serverAccess(options: Options) {
  const sockets = new Map<Socket, string>()
  const panels = new Map<string, Panel>()
  const store = new AccessStore(options.databasePath + ".access", (id) => {
    for (const [socket, device] of sockets) if (device === id) socket.destroy()
    for (const [key, panel] of panels) if (panel.id === id) panels.delete(key)
  })
  const { owner, publicOrigin } = options
  const sharing = new Sharing(options)
  if (
    owner &&
    (options.host !== "127.0.0.1" ||
      !publicOrigin ||
      !/^https:\/\/[\w.-]+\.ts\.net(:\d+)?$/.test(publicOrigin))
  )
    throw new Error(
      "Tailscale owner setup requires a loopback listener and an exact Tailscale HTTPS origin."
    )
  if (
    publicOrigin &&
    (new URL(publicOrigin).origin !== publicOrigin || !publicOrigin.startsWith("https://"))
  )
    throw new Error("PODLIST_ORIGIN must be an HTTPS origin")
  if (!store.claimed)
    console.log("PodList is locked. Open /devices. The private setup code is in", store.setupPath)
  const pages = new Map([
    [
      "/devices",
      Response.text(file("index.html"), {
        contentType: "text/html; charset=utf-8",
        headers: privateHeaders
      })
    ],
    [
      "/devices.js",
      Response.text(file("devices.js"), {
        contentType: "text/javascript; charset=utf-8",
        headers: privateHeaders
      })
    ],
    [
      "/devices.css",
      Response.text(file("devices.css"), {
        contentType: "text/css; charset=utf-8",
        headers: privateHeaders
      })
    ]
  ])
  const middleware = <E, R>(app: Effect.Effect<Response.HttpServerResponse, E, R>) =>
    Effect.gen(function* () {
      const request = yield* HttpServerRequest.HttpServerRequest
      const { headers, method } = request
      const path = request.url.split("?")[0]!
      const socket = NodeHttpServerRequest.toIncomingMessage(request).socket
      const local = socket.remoteAddress === "127.0.0.1" || socket.remoteAddress === "::1"
      const host = headers.host ?? ""
      if (!/^[a-z0-9.-]+(:\d+)?$|^\[::1\](:\d+)?$/i.test(host))
        return Response.empty({ status: 400 })
      const direct = local && loopback(host.replace(/:\d+$/, ""))
      const origin = (direct ? "http://" : "https://") + host
      if (publicOrigin && !direct && origin !== publicOrigin) return Response.empty({ status: 421 })
      const page = pages.get(path)
      if (page && method === "GET") return page
      const authorization = headers.authorization
      const bearer = authorization?.startsWith("Bearer ") ? authorization.slice(7) : ""
      const cookie = direct ? "podlist-local" : "__Host-podlist"
      const credential = authorization ? bearer : (request.cookies[cookie] ?? "")
      if (method === "GET" && path === "/api/health") {
        return yield* HttpEffect.withPreResponseHandler(
          wireCompressionMiddleware(app),
          (_, response) =>
            Effect.succeed(
              Response.setHeader(
                Response.setHeader(response, "cache-control", "no-store"),
                "x-podlist-pairing",
                store.authenticate(credential) ? "paired" : "required"
              )
            )
        )
      }
      const unsafe = method !== "GET" && method !== "HEAD"
      if (
        !bearer &&
        ((headers.origin && headers.origin !== origin) ||
          (unsafe && headers["sec-fetch-site"] && headers["sec-fetch-site"] !== "same-origin") ||
          (unsafe && request.cookies[cookie] && !headers.origin))
      )
        return json({ error: "Use the server's own address." }, 403)
      if (path === "/api/access" && method === "POST") {
        if (!/^application\/json(?:;|$)/i.test(headers["content-type"] ?? ""))
          return json({ error: "JSON required." }, 415)
        const input = yield* request.json.pipe(
          Effect.provideService(HttpIncomingMessage.MaxBodySize, ByteSize.bytes(4096)),
          Effect.orElseSucceed(() => null)
        )
        if (!input || typeof input !== "object" || Array.isArray(input))
          return json({ error: "Invalid request." }, 400)
        const body = input as Record<string, unknown>
        const action = text(body.action),
          id = text(body.id)
        const ownerMatch = !!(
          owner &&
          local &&
          publicOrigin === origin &&
          headers["tailscale-user-login"] === owner
        )
        const result = yield* Effect.tryPromise({
          try: async () => {
            const now = Date.now()
            for (const [key, p] of panels) if (p.expires <= now) panels.delete(key)
            const panel = panels.get(credential)
            const device =
              panel?.origin === origin ? store.device(panel.id) : store.authenticate(credential)
            if (action === "status") {
              return json({
                serverId: store.id,
                name: store.name,
                claimed: store.claimed,
                canClaim: !store.claimed && ownerMatch,
                device: device ?? null,
                ...(device?.admin ? { ...store.list(), sharing: await sharing.status() } : {})
              })
            }
            if (action === "pair" || action === "claim" || action === "recover") {
              if (action === "claim" && (!ownerMatch || !headers.origin))
                throw new AccessError(403, "Use the setup code on the server.")
              if (action === "recover" && body.confirm !== true)
                throw new AccessError(400, "Confirm recovery first.")
              if (body.serverId && body.serverId !== store.id)
                throw new AccessError(409, "This link is for a different server.")
              if (device && action !== "recover")
                throw new AccessError(409, "Already paired. Use another device.")
              const session = store.pair({
                name: text(body.name),
                code: text(body.code),
                owner: action === "claim",
                origin,
                recovery: action === "recover"
              })
              if (body.native === true && !headers.origin)
                return json({ ...session, serverId: store.id })
              return Response.setCookieUnsafe(json({ ok: true }), cookie, session.token, {
                path: "/",
                secure: !direct,
                httpOnly: true,
                sameSite: "strict",
                maxAge: "365 days"
              })
            }
            if (!device) throw new AccessError(401, "Pair this device to continue.")
            if (action === "logout") {
              store.remove(device.id)
              return Response.setCookieUnsafe(json({ ok: true }), cookie, "", {
                path: "/",
                secure: !direct,
                httpOnly: true,
                sameSite: "strict",
                maxAge: 0
              })
            }
            if (!device.admin) throw new AccessError(403, "Administrator access required.")
            if (action === "panel" && bearer && !panel) {
              if (panels.size >= 128) throw new AccessError(429, "Too many management windows.")
              const ticket = randomBytes(32).toString("base64url")
              panels.set(ticket, { id: device.id, origin, expires: now + 600000 })
              return json({ ticket })
            }
            if (action === "invite") {
              const target = publicOrigin ?? origin
              const invite = store.invite(device.id, body.admin === true, target)
              const link = target + "/devices#pair=" + invite.code + "&server=" + store.id
              const qr = qrcode(0, "M")
              qr.addData(link)
              qr.make()
              return json({ ...invite, link, qr: qr.createDataURL(6) })
            }
            if (action === "revoke") store.remove(id)
            else if (action === "role") store.role(id, body.admin === true)
            else if (action === "cancel") store.cancel(id)
            else if (action === "rename") store.rename(body.name)
            else if (action === "recovery") return json({ code: store.recovery() })
            else if (action === "sharing") await sharing.set(body.enable === true)
            else throw new AccessError(400, "Unknown request.")
            return json({ ok: true })
          },
          catch: (e) => e
        }).pipe(
          Effect.catch((e) =>
            Effect.succeed(
              e instanceof AccessError
                ? json({ error: e.message }, e.status)
                : json({ error: "Could not update access." }, 500)
            )
          )
        )
        return result
      }
      const active = store.authenticate(credential)
      if (!active) {
        if (
          method === "GET" &&
          !path.startsWith("/api/") &&
          !headers.upgrade &&
          headers.accept?.includes("text/html")
        )
          return Response.redirect("/devices", { status: 303, headers: privateHeaders })
        return json({ error: "Pair this device at /devices." }, 401)
      }
      if (headers.upgrade || path.endsWith("/audio")) {
        if (!sockets.has(socket)) socket.once("close", () => sockets.delete(socket))
        sockets.set(socket, active.id)
      }
      return yield* HttpEffect.withPreResponseHandler(
        wireCompressionMiddleware(app),
        (_, response) =>
          Effect.succeed(
            path.startsWith("/api/")
              ? Response.setHeader(response, "cache-control", "private, no-store")
              : response
          )
      )
    })
  return { middleware, store }
}

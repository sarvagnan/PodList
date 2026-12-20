import { createHash } from "node:crypto"
import { readFile, stat, writeFile } from "node:fs/promises"
import { extname, join, normalize, sep } from "node:path"
import { pathToFileURL } from "node:url"
import {
  app,
  BrowserWindow,
  clipboard,
  dialog,
  ipcMain,
  Menu,
  type MenuItemConstructorOptions,
  nativeImage,
  nativeTheme,
  net,
  protocol,
  safeStorage,
  session,
  shell
} from "electron"
import {
  type PodListLink,
  parsePodListLink,
  podListLinkForPath
} from "../../web/src/lib/podListLink.ts"
import type { ObjectValue } from "./automation/handler.ts"
import { AutomationListener, endpoint } from "./automation/listener.ts"
import { BringOverSource } from "./bring-over-source.ts"
import { desktopEntry, registerDesktopAssociations } from "./desktop-associations.ts"
import { hiddenMenu } from "./hidden-window.ts"
import { type OpenedOpml, opmlByteLimit, opmlPath, readOpmlFile } from "./native-opml.ts"
import { type ArtworkResizer, createArtworkCache, publisherMedia } from "./publisher-media.ts"
import { publisherRequest } from "./publisher-requests.ts"
import { checkServer, serverOrigin } from "./server-connection.ts"
import { loadTrackpad } from "./trackpad.ts"

// The Mac app carries its own copy of the web app (ADR 0005), served from
// app://podlist so it opens without the server. Requests for /api/… are passed on to
// the PodList server by this process, so the web app talks to its own origin exactly
// as it does on the phone. Each server gets its own browser profile, and so its own
// local database.

// A separate profile (local database, saved server) for tests.
if (process.env.PODLIST_USER_DATA) app.setPath("userData", process.env.PODLIST_USER_DATA)
// Test-only capture mode. Set the activation policy before creating any native UI.
const hiddenWindow = process.env.PODLIST_HIDDEN_WINDOW === "1"
if (hiddenWindow && process.platform === "darwin") app.setActivationPolicy("accessory")
if (app.isPackaged && process.platform === "linux") app.setDesktopName(desktopEntry)
const openExternal = (url: string) => {
  if (!hiddenWindow) return shell.openExternal(url)
}

const scheme = "app"
/** A step's message inside the menu's own quotes: its quotes become single ones (TYPE-08). */
const inner = (message: string) => message.replace(/“/g, "‘").replace(/”/g, "’")

const appOrigin = `${scheme}://podlist`

// A secure, standard origin: OPFS, Web Locks and media streaming work as on https.
protocol.registerSchemesAsPrivileged([
  {
    scheme,
    privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true }
  }
])

/** The built web app: inside the app bundle, or packages/web/dist-desktop when run from source. */
const webRoot = normalize(
  process.env.PODLIST_WEB_ROOT ??
    (app.isPackaged
      ? join(process.resourcesPath, "web")
      : join(import.meta.dirname, "../../web/dist-desktop"))
)

const configFile = () => join(app.getPath("userData"), "config.json")

type Appearance = "system" | "light" | "dark"

interface Config {
  readonly appearance?: Appearance
  readonly mcpEnabled?: boolean
  readonly standalone?: boolean
  readonly standaloneCreated?: boolean
  readonly bringOverOffer?: string | null
  readonly serverUrl?: string
  readonly lastServer?: string
  readonly devices?: Record<string, { encrypted: string; serverId: string }>
  readonly bounds?: { x: number; y: number; width: number; height: number }
}

const loadConfig = async (): Promise<Config> => {
  try {
    return JSON.parse(await readFile(configFile(), "utf8")) as Config
  } catch {
    return {}
  }
}
let config: Config = {}
let configLoaded = false
let configWrites = Promise.resolve()
const readConfig = () => config
const reportConfigError = (error: unknown) =>
  console.warn("Could not save PodList settings.", error)
const updateConfig = (update: (previous: Config) => Config) => {
  const write = configWrites.then(async () => {
    const next = update(config)
    if (next === config) return
    await writeFile(configFile(), JSON.stringify(next, null, 2))
    config = next
  })
  configWrites = write.catch(() => {})
  return write
}

/** PODLIST_URL wins (development and tests), then the saved address. */
const serverUrl = (saved = config) => process.env.PODLIST_URL ?? saved.serverUrl
const standaloneSelected = (saved = config) =>
  serverUrl(saved) === undefined && saved.standalone === true
const hasLibrary = () => serverUrl() !== undefined || standaloneSelected()

const bridgeBinary = app.isPackaged
  ? join(process.resourcesPath, process.platform === "win32" ? "podlist-mcp.exe" : "podlist-mcp")
  : join(
      import.meta.dirname,
      "../build/mcp",
      process.platform === "win32" ? "podlist-mcp.exe" : "podlist-mcp"
    )
let automationReady = false
let nextCall = 0
let quitting = false
let canQuit = false
const calls = new Map<
  number,
  { contents: Electron.WebContents; resolve: (value: unknown) => void; reject: (e: Error) => void }
>()
const automation = new AutomationListener(
  bridgeBinary,
  app.getPath("userData"),
  (name: string, args: ObjectValue) => {
    const contents = window?.webContents
    if (
      !contents ||
      contents.isDestroyed() ||
      !automationReady ||
      !contents.getURL().startsWith(`${appOrigin}/`)
    )
      return Promise.reject(new Error("Open a Library in PodList first."))
    return new Promise((resolve, reject) => {
      const id = ++nextCall
      const timer = setTimeout(() => {
        calls.delete(id)
        reject(new Error("PodList did not finish the action. Check the app before retrying."))
      }, 30000)
      calls.set(id, {
        contents,
        resolve: (value) => {
          clearTimeout(timer)
          resolve(value)
        },
        reject: (e) => {
          clearTimeout(timer)
          reject(e)
        }
      })
      contents.send("podlist:automation-call", id, name, args)
    })
  }
)
const automationStatus = () => ({
  enabled: readConfig().mcpEnabled === true,
  error: automation.error,
  command: `${JSON.stringify(bridgeBinary)} --socket ${JSON.stringify(endpoint(app.getPath("userData")))}`,
  configuration: automation.configuration
})
const trustedAutomation = (event: Electron.IpcMainInvokeEvent | Electron.IpcMainEvent) =>
  event.sender === window?.webContents &&
  event.senderFrame === event.sender.mainFrame &&
  event.sender.getURL().startsWith(`${appOrigin}/`)

const contentTypes: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8"
}

const IMMUTABLE_ASSET_MAX_BYTES = 8 * 1024 * 1024
const immutableAssetCache = new Map<
  string,
  { readonly bytes: Buffer; readonly contentType: string }
>()
let immutableAssetBytes = 0

const rememberImmutableAsset = (
  key: string,
  entry: { readonly bytes: Buffer; readonly contentType: string }
) => {
  if (entry.bytes.byteLength > IMMUTABLE_ASSET_MAX_BYTES) return
  if (immutableAssetCache.has(key)) {
    const existing = immutableAssetCache.get(key)!
    immutableAssetBytes -= existing.bytes.byteLength
    immutableAssetCache.delete(key)
  }
  while (
    immutableAssetCache.size > 0 &&
    immutableAssetBytes + entry.bytes.byteLength > IMMUTABLE_ASSET_MAX_BYTES
  ) {
    const oldestKey = immutableAssetCache.keys().next().value
    if (oldestKey === undefined) break
    const oldest = immutableAssetCache.get(oldestKey)
    if (oldest) immutableAssetBytes -= oldest.bytes.byteLength
    immutableAssetCache.delete(oldestKey)
  }
  immutableAssetCache.set(key, entry)
  immutableAssetBytes += entry.bytes.byteLength
}

/** A file from the web build; any other path is a route, so it gets index.html. */
const serveFile = async (pathname: string) => {
  const decoded = decodeURIComponent(pathname)
  const isHashedAsset = decoded.startsWith("/assets/")
  if (isHashedAsset) {
    const cached = immutableAssetCache.get(decoded)
    if (cached !== undefined) {
      return new Response(new Uint8Array(cached.bytes), {
        headers: {
          "content-type": cached.contentType,
          "cache-control": "public, max-age=31536000, immutable"
        }
      })
    }
  }
  const wanted = normalize(join(webRoot, decoded))
  const inside = wanted.startsWith(webRoot + sep)
  const isFile = inside && (await stat(wanted).catch(() => null))?.isFile() === true
  const file = isFile ? wanted : join(webRoot, "index.html")
  const contentType = contentTypes[extname(file)] ?? "application/octet-stream"
  const bytes = await readFile(file)
  if (isFile && isHashedAsset) {
    rememberImmutableAsset(decoded, { bytes, contentType })
    return new Response(new Uint8Array(bytes), {
      headers: {
        "content-type": contentType,
        "cache-control": "public, max-age=31536000, immutable"
      }
    })
  }
  return new Response(new Uint8Array(bytes), {
    headers: {
      "content-type": contentType,
      "cache-control": "no-cache"
    }
  })
}

/** net.fetch decodes compressed bodies, so a streamed response must not decode twice. */
const decodedResponse = (upstream: Response) => {
  const headers = new Headers(upstream.headers)
  if (headers.has("content-encoding")) {
    headers.delete("content-encoding")
    headers.delete("content-length")
  }
  return new Response(upstream.body, {
    status: upstream.status,
    statusText: upstream.statusText,
    headers
  })
}

// The renderer and publisher network stack never receive server credentials.
const serverHeaders = (origin: string, initial?: HeadersInit) => {
  const headers = new Headers(initial)
  headers.delete("authorization")
  headers.delete("cookie")
  const device = readConfig().devices?.[origin]
  if (device)
    headers.set(
      "Authorization",
      "Bearer " + safeStorage.decryptString(Buffer.from(device.encrypted, "base64"))
    )
  return headers
}
const access = async (origin: string, body: Record<string, unknown>) => {
  const response = await fetch(new URL("/api/access", origin), {
    method: "POST",
    headers: serverHeaders(origin, { "Content-Type": "application/json" }),
    redirect: "error",
    credentials: "omit",
    signal: AbortSignal.timeout(8000),
    body: JSON.stringify(body)
  })
  if (!response.ok) throw new Error("Access denied")
  return (await response.json()) as { token?: string; serverId?: string; ticket?: string }
}
const showDevices = async () => {
  const server = serverUrl()
  if (!server) return
  try {
    const origin = serverOrigin(server)
    const { ticket } = await access(origin, { action: "panel" })
    if (!ticket) throw new Error("Invalid device link")
    await shell.openExternal(origin + "/devices#manage=" + encodeURIComponent(ticket))
  } catch {
    dialog.showErrorBox(
      "Cannot manage devices",
      "Use an administrator device or pair again using Change Server."
    )
  }
}

/** Passes an API request to the server. Unreachable, it fails like a network error. */
const forward = async (request: Request, server: string) => {
  const url = new URL(request.url)
  const hasBody = request.method !== "GET" && request.method !== "HEAD"
  let upstream: Response
  try {
    const target = new URL(url.pathname + url.search, server)
    if (target.origin !== new URL(server).origin || target.pathname === "/api/access")
      return new Response(null, { status: 403 })
    upstream = await net.fetch(target.href, {
      redirect: "error",
      credentials: "omit",
      method: request.method,
      headers: serverHeaders(target.origin, request.headers),
      ...(hasBody ? { body: await request.arrayBuffer() } : {})
    })
  } catch {
    return Response.error()
  }
  return decodedResponse(upstream)
}

const standaloneArtworkCache = createArtworkCache({
  cacheDir: join(app.getPath("userData"), "artwork-cache")
})

const resizeArtwork: ArtworkResizer = (bytes, size, contentType) => {
  if (/^image\/(?:svg\+xml|gif)\b/i.test(contentType)) return null
  const image = nativeImage.createFromBuffer(Buffer.from(bytes))
  if (image.isEmpty()) return null
  const { width, height } = image.getSize()
  if (width <= 0 || height <= 0 || (width <= size && height <= size)) return null
  const resized =
    width >= height
      ? image.resize({ width: size, quality: "good" })
      : image.resize({ height: size, quality: "good" })
  if (resized.isEmpty()) return null
  const isJpeg = /^image\/jpe?g\b/i.test(contentType)
  const encoded = isJpeg ? resized.toJPEG(82) : resized.toPNG()
  if (encoded.byteLength === 0 || encoded.byteLength >= bytes.byteLength) return null
  return {
    bytes: new Uint8Array(encoded),
    contentType: isJpeg ? "image/jpeg" : "image/png"
  }
}

/** Standalone and each server own a separate SQLite and OPFS profile. */
const profileFor = (server: string | null) => {
  const partition =
    server === null
      ? "persist:standalone"
      : `persist:${createHash("sha256").update(new URL(server).origin).digest("hex").slice(0, 16)}`
  const profile = session.fromPartition(partition)
  if (!profile.protocol.isProtocolHandled(scheme)) {
    profile.protocol.handle(scheme, async (request) => {
      const url = new URL(request.url)
      if (`${url.protocol}//${url.host}` !== appOrigin) return new Response(null, { status: 403 })
      if (url.pathname === "/bring-over/audio") {
        const id = url.searchParams.get("id")
        if (
          server === null ||
          server !== serverUrl() ||
          !id ||
          id.length > 256 ||
          request.method !== "GET"
        )
          return new Response(null, { status: 404 })
        try {
          return await bringOverSource.audio(id, request.signal)
        } catch {
          return new Response(null, { status: 404 })
        }
      }
      if (url.pathname === "/audio-download") return publisherMedia(request, url, "audio")
      if (url.pathname === "/publisher/artwork" && server === null)
        return publisherMedia(request, url, "artwork", fetch, {
          artworkCache: standaloneArtworkCache,
          resizeArtwork
        })
      if (url.pathname.startsWith("/publisher/"))
        return server === null
          ? publisherRequest(request, url)
          : new Response(null, { status: 404 })
      if (url.pathname.startsWith("/api/"))
        return server === null ? new Response(null, { status: 404 }) : forward(request, server)
      return serveFile(url.pathname)
    })
  }
  return partition
}

const preload = join(import.meta.dirname, "preload.cjs")
const bringOverSource = new BringOverSource(appOrigin, () => profileFor(null), preload)
const setupPage = join(import.meta.dirname, "setup.html")
const setupUrl = pathToFileURL(setupPage).href
const trustedSetup = (event: Electron.IpcMainInvokeEvent) =>
  event.sender === window?.webContents &&
  event.senderFrame === event.sender.mainFrame &&
  event.sender.getURL() === setupUrl

/** The Controls menu: the web app plays, skips and moves between Chapters. */
const sendControl = (command: string) =>
  void window?.webContents.executeJavaScript(
    `document.dispatchEvent(new CustomEvent("podlist:control", { detail: ${JSON.stringify(command)} }))`
  )

/** Menu commands the web app carries out ("podlist:command"). */
const sendCommand = (command: string) =>
  void window?.webContents.executeJavaScript(
    `document.dispatchEvent(new CustomEvent("podlist:command", { detail: ${JSON.stringify(command)} }))`
  )

/** Go menu destinations: the web app's own screens. */
const goTo = (path: string) => {
  if (window === undefined) return
  void window.webContents.executeJavaScript(
    `document.dispatchEvent(new CustomEvent("podlist:go", { detail: ${JSON.stringify(path)} }))`
  )
}

const goBack = (win: BrowserWindow) => {
  if (win.webContents.navigationHistory.canGoBack()) win.webContents.navigationHistory.goBack()
}
const goForward = (win: BrowserWindow) => {
  if (win.webContents.navigationHistory.canGoForward())
    win.webContents.navigationHistory.goForward()
}

/** The steps Edit › Undo and Redo will act on, as the web app reports them. */
/** The page's next Undo and Redo steps, and whether a text field (with its own undo) has
 * focus: with neither, Edit › Undo and Redo are dimmed. */
const undoLabels: { undo: string | null; redo: string | null; editing: boolean } = {
  undo: null,
  redo: null,
  editing: false
}

/**
 * Edit › Undo and Redo: text fields keep their own; elsewhere the web app takes back (or
 * redoes) its last step through its Cmd-Z handler, which the menu would otherwise swallow.
 */
const undo = async (win: BrowserWindow, redo: boolean) => {
  const editing = (await win.webContents.executeJavaScript(`(() => {
    const el = document.activeElement
    const editing = !!el && (el.isContentEditable || el.tagName === "TEXTAREA" ||
      (el.tagName === "INPUT" && !["checkbox", "radio", "range", "button"].includes(el.type)))
    if (!editing) document.dispatchEvent(new KeyboardEvent("keydown", { key: "z", metaKey: true, shiftKey: ${redo}, bubbles: true, cancelable: true }))
    return editing
  })()`)) as boolean
  if (editing) {
    if (redo) win.webContents.redo()
    else win.webContents.undo()
  }
}

/** What a row tells the shell for its right-click menu (data-row-menu; the web app's
 * components/lists/RowMenu.tsx). */
interface RowMenu {
  readonly id: string
  readonly items: ReadonlyArray<{
    readonly label: string
    readonly checked?: boolean
    readonly enabled?: boolean
  } | null>
  /** The row's page in the app, offered as a link to the server. */
  readonly link?: string
}

/** The page's commands are in sentence case; a Mac menu's are in title case. */
const small = new Set(["a", "an", "the", "to", "from", "in", "of", "on", "for", "and", "or"])
const titleCase = (label: string) =>
  label
    .split(" ")
    .map((word, i) =>
      i > 0 && small.has(word) ? word : word.charAt(0).toUpperCase() + word.slice(1)
    )
    .join(" ")

const rowMenu = (win: BrowserWindow, row: RowMenu): MenuItemConstructorOptions[] => {
  const send = (label: string) => () =>
    void win.webContents.executeJavaScript(
      `document.dispatchEvent(new CustomEvent("podlist:row-menu", { detail: ${JSON.stringify({ id: row.id, label })} }))`
    )
  const server = serverUrl()
  const appLink = row.link === undefined ? null : podListLinkForPath(row.link)
  const shared =
    row.link === undefined || server === undefined ? undefined : new URL(row.link, server).href
  return [
    ...row.items.map((item): MenuItemConstructorOptions =>
      item === null
        ? { type: "separator" }
        : item.checked === undefined
          ? {
              label: titleCase(item.label),
              enabled: item.enabled ?? true,
              click: send(item.label)
            }
          : {
              label: titleCase(item.label),
              type: "checkbox",
              checked: item.checked,
              enabled: item.enabled ?? true,
              click: send(item.label)
            }
    ),
    ...(appLink
      ? [
          { type: "separator" as const },
          { label: "Copy PodList Link", click: () => clipboard.writeText(appLink) }
        ]
      : []),
    ...(shared === undefined
      ? []
      : ([
          { type: "separator" },
          { label: "Open in Browser", click: () => void openExternal(shared) },
          { label: "Copy Link", click: () => clipboard.writeText(shared) }
        ] satisfies MenuItemConstructorOptions[]))
  ]
}

/** Right-click: what a Mac app offers for links, selected text and text fields (BROWSER-06). */
const contextMenu = (
  win: BrowserWindow,
  params: Electron.ContextMenuParams
): MenuItemConstructorOptions[] => {
  const items: MenuItemConstructorOptions[] = []
  const link = params.linkURL
  if (link) {
    if (/^https?:/.test(link))
      items.push({ label: "Open Link in Browser", click: () => openExternal(link) })
    const inApp = link.startsWith(`${appOrigin}/`)
    const path = inApp ? new URL(link).pathname : ""
    const appLink = podListLinkForPath(path)
    if (appLink)
      items.push({ label: "Copy PodList Link", click: () => clipboard.writeText(appLink) })
    const server = serverUrl()
    const shared =
      inApp && server !== undefined ? new URL(link.slice(appOrigin.length), server).href : link
    if (!appLink || server)
      items.push({ label: "Copy Link", click: () => clipboard.writeText(shared) })
  }
  if (params.isEditable) {
    items.push(
      ...(items.length > 0 ? [{ type: "separator" } as const] : []),
      // Suggestions precede dictionary and editing commands in Mac text menus (BROWSER-07).
      ...(params.misspelledWord
        ? [
            ...(params.dictionarySuggestions.length > 0
              ? params.dictionarySuggestions.map((suggestion) => ({
                  label: suggestion,
                  click: () => win.webContents.replaceMisspelling(suggestion)
                }))
              : [{ label: "No Guesses Found", enabled: false }]),
            { type: "separator" } as const,
            {
              label: "Add to Dictionary",
              click: () =>
                win.webContents.session.addWordToSpellCheckerDictionary(params.misspelledWord)
            },
            { type: "separator" } as const
          ]
        : []),
      { role: "undo", enabled: params.editFlags.canUndo },
      { role: "redo", enabled: params.editFlags.canRedo },
      { type: "separator" },
      { role: "cut", enabled: params.editFlags.canCut },
      { role: "copy", enabled: params.editFlags.canCopy },
      { role: "paste", enabled: params.editFlags.canPaste },
      { role: "selectAll" }
    )
  } else if (params.selectionText.trim()) {
    const text = params.selectionText.trim()
    items.push(
      ...(items.length > 0 ? [{ type: "separator" } as const] : []),
      { role: "copy" },
      {
        label: `Look Up “${text.length > 24 ? `${text.slice(0, 24)}…` : text}”`,
        click: () => win.webContents.showDefinitionForSelection()
      }
    )
  }
  if (items.length === 0) {
    const history = win.webContents.navigationHistory
    items.push(
      { label: "Back", enabled: history.canGoBack(), click: () => goBack(win) },
      { label: "Forward", enabled: history.canGoForward(), click: () => goForward(win) },
      { type: "separator" },
      { label: "Reload", click: () => win.webContents.reload() }
    )
  }
  return items
}

let refreshingFeeds = false
let canShowRestoredEntries = false
let canOpenCreatedView = false
const paneMenu = { sidebar: true, inspector: false, canToggle: false }
let window: BrowserWindow | undefined
const pendingLinks: PodListLink[] = []
const pendingOpml: string[] = []

const receiveOpml = (path: string) => {
  if (pendingOpml.includes(path)) return
  if (pendingOpml.length === 64) pendingOpml.shift()
  pendingOpml.push(path)
  if (window && !window.isDestroyed()) window.webContents.send("podlist:opml-available")
}

const receiveArgument = (argument: string) => {
  const path = opmlPath(argument)
  if (path) receiveOpml(path)
  else receiveLink(argument)
}

const chooseNativeOpml = async () => {
  if (!window || hiddenWindow) return
  const { canceled, filePaths } = await dialog.showOpenDialog(window, {
    title: "Import OPML",
    properties: ["openFile", "multiSelections"],
    filters: [{ name: "OPML", extensions: ["opml", "xml"] }]
  })
  if (!canceled) for (const path of filePaths) receiveOpml(path)
}

const receiveLink = (input: string) => {
  const link = parsePodListLink(input)
  if (!link) return
  if (pendingLinks.length === 64) pendingLinks.shift()
  pendingLinks.push(link)
  if (window && !window.isDestroyed()) window.webContents.send("podlist:links-available")
}

const showLibrary = () => {
  if (hiddenWindow || !app.isReady() || !configLoaded) return
  if (!window || window.isDestroyed()) {
    createWindow()
    return
  }
  if (window.isMinimized()) window.restore()
  window.show()
  window.focus()
}

const flushPlayback = async (target = window) => {
  if (!target || target.isDestroyed() || !target.webContents.getURL().startsWith(`${appOrigin}/`))
    return
  let timer: ReturnType<typeof setTimeout> | undefined
  try {
    await Promise.race([
      target.webContents.executeJavaScript("globalThis.podlistFlushPlayback?.()"),
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, 3000)
      })
    ])
  } catch {
    // Shutdown and connection changes still work if the renderer has exited.
  } finally {
    clearTimeout(timer)
  }
}

const showSetup = async (target = window) => {
  await flushPlayback(target)
  if (target && target === window && !target.isDestroyed()) await target.loadFile(setupPage)
}

const createWindow = () => {
  const server = serverUrl()
  const standalone = standaloneSelected()
  const trackpad = loadTrackpad()
  const { bounds } = readConfig()
  const win = new BrowserWindow({
    ...(window?.getBounds() ?? bounds ?? { width: 1280, height: 820 }),
    minWidth: 760,
    minHeight: 500,
    title: "PodList",
    backgroundColor: nativeTheme.shouldUseDarkColors ? "#202124" : "#f6f5f2",
    show: false,
    ...(hiddenWindow ? { focusable: false } : {}),
    webPreferences: {
      // A closed Library is hidden so polling, media sessions and transfers keep running.
      ...(standalone || server !== undefined || hiddenWindow
        ? { backgroundThrottling: false }
        : {}),
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
      preload,
      ...(standalone || server !== undefined ? { partition: profileFor(server ?? null) } : {}),
      additionalArguments: [
        ...(standalone ? ["--podlist-standalone"] : []),
        ...(trackpad ? ["--podlist-trackpad"] : [])
      ]
    }
  })
  window = win
  if (trackpad) {
    try {
      trackpad.start(win.getNativeWindowHandle(), (phase, x, y, dx, dy) => {
        if (
          window !== win ||
          win.isDestroyed() ||
          !win.webContents.getURL().startsWith(`${appOrigin}/`)
        )
          return
        const zoom = win.webContents.getZoomFactor()
        win.webContents.send("podlist:trackpad-scroll", {
          phase,
          x: x / zoom,
          y: y / zoom,
          dx: dx / zoom,
          dy: dy / zoom
        })
      })
      win.once("closed", () => {
        if (window === win) trackpad.stop()
      })
    } catch (error) {
      console.warn("Could not start the PodList trackpad monitor.", error)
    }
  }
  automationReady = false
  win.webContents.on("did-start-navigation", (_event, _url, inPlace, mainFrame) => {
    // In-page navigation keeps the renderer, and its automation handler, mounted.
    if (!mainFrame || inPlace) return
    automationReady = false
    for (const [id, call] of calls)
      if (call.contents === win.webContents) {
        call.reject(new Error("The Library changed. Retry the action."))
        calls.delete(id)
      }
  })
  if (!hiddenWindow) win.once("ready-to-show", () => win.show())
  // A Mac window is titled by what it shows, without the app's name (the page's tab title
  // ends "· PodList", which a browser tab needs and a window doesn't).
  win.on("page-title-updated", (event, title) => {
    event.preventDefault()
    win.setTitle(title.replace(/ · PodList$/, "") || "PodList")
  })
  win.on("close", (event) => {
    if (!quitting && hasLibrary()) {
      event.preventDefault()
      win.hide()
    }
    if (!quitting && window === win) {
      const bounds = win.getBounds()
      void updateConfig((previous) => ({ ...previous, bounds })).catch(reportConfigError)
    }
  })

  // Links away from the app open in the default browser.
  // Of files, only the setup page: a file dropped on the window must not replace the app
  // (DRAG-01).
  const inApp = (url: string) => {
    if (url === setupUrl) return true
    if (!url.startsWith(`${appOrigin}/`)) return false
    const path = new URL(url).pathname
    return (
      path !== "/audio-download" &&
      !path.startsWith("/bring-over/") &&
      !path.startsWith("/publisher/") &&
      !path.startsWith("/api/")
    )
  }
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:/.test(url)) void openExternal(url)
    return { action: "deny" }
  })
  win.webContents.on("will-navigate", (event, url) => {
    if (inApp(url)) return
    event.preventDefault()
    if (/^https?:/.test(url)) void openExternal(url)
  })
  win.webContents.on("context-menu", (_event, params) => {
    if (hiddenWindow) return
    void (async () => {
      // On a row (an Episode, an Entry, a Subscription), its commands as a native menu.
      // Native editing, selection and links take precedence over row commands (BROWSER-06).
      const keyboard = params.menuSourceType === "keyboard"
      const native =
        params.isEditable || params.selectionText !== "" || (!keyboard && params.linkURL !== "")
      const source = keyboard
        ? "document.activeElement"
        : `document.elementFromPoint(${params.x}, ${params.y})`
      const row = native
        ? null
        : ((await win.webContents
            .executeJavaScript(
              `(() => { const el = ${source}?.closest("[data-row-menu]"); return el ? JSON.parse(el.dataset.rowMenu) : null })()`
            )
            .catch(() => null)) as RowMenu | null)
      const items = row ? rowMenu(win, row) : contextMenu(win, params)
      if (items.length)
        Menu.buildFromTemplate(items).popup({
          window: win,
          ...(params.menuSourceType ? { sourceType: params.menuSourceType } : {})
        })
    })()
  })
  // Three-finger swipes and mouse back/forward buttons walk history (BROWSER-09).
  win.on("swipe", (_event, direction) => {
    if (direction === "right") goBack(win)
    if (direction === "left") goForward(win)
  })
  win.on("app-command", (_event, command) => {
    if (command === "browser-backward") goBack(win)
    if (command === "browser-forward") goForward(win)
  })

  void (standalone || server !== undefined ? win.loadURL(`${appOrigin}/`) : win.loadFile(setupPage))
  return win
}

/** Replaces the window, for a new server and so a new profile. */
const reopen = () => {
  bringOverSource.close()
  const previous = window
  createWindow()
  previous?.destroy()
}

let checkingServer = false

/** Keep the current Library available until the new address is confirmed. */
const connect = async (address: string): Promise<string | null> => {
  let origin: string
  try {
    const link = new URL(address)
    origin = serverOrigin(
      link.pathname === "/devices" && link.hash && !link.username && !link.password && !link.search
        ? link.origin
        : address
    )
  } catch (error) {
    return error instanceof Error ? error.message : "Enter a server address."
  }
  if (checkingServer) return "Checking connection…"
  const source = window
  checkingServer = true
  try {
    const link = new URL(address)
    if (link.hash) {
      const fields = new URLSearchParams(link.hash.slice(1))
      const code = fields.get("pair"),
        serverId = fields.get("server")
      if (
        !code ||
        !serverId ||
        (readConfig().devices?.[origin] && readConfig().devices?.[origin]?.serverId !== serverId)
      )
        return "Use a link from the same PodList server."
      if (
        !safeStorage.isEncryptionAvailable() ||
        (process.platform === "linux" && safeStorage.getSelectedStorageBackend() === "basic_text")
      )
        return "Unlock the system password store before pairing."
      const result = await access(origin, {
        action: "pair",
        native: true,
        name: "PodList Desktop",
        code,
        serverId
      })
      if (!result.token || result.serverId !== serverId)
        return "Check the server and create another link."
      const encrypted = safeStorage.encryptString(result.token).toString("base64")
      await updateConfig((previous) => ({
        ...previous,
        devices: { ...previous.devices, [origin]: { encrypted, serverId } }
      }))
    }
    const problem = await checkServer(origin, (url, init) =>
      net.fetch(url, { ...init, headers: serverHeaders(origin) })
    )
    if (problem) return problem
    if (source !== window || source?.isDestroyed() || source?.webContents.getURL() !== setupUrl)
      return "Connection cancelled."
    await updateConfig((previous) => ({
      ...previous,
      standalone: false,
      serverUrl: origin,
      lastServer: origin,
      standaloneCreated: standaloneSelected(previous) || previous.standaloneCreated === true,
      bringOverOffer: standaloneSelected(previous) ? origin : (previous.bringOverOffer ?? null)
    }))
    reopen()
    return null
  } catch {
    return "Could not pair. Check the address and paste a fresh pairing link from Devices."
  } finally {
    checkingServer = false
  }
}

const changeServer = async () => {
  if (!window || hiddenWindow || !serverUrl() || process.env.PODLIST_URL !== undefined) return
  const source = window
  const { response } = await dialog.showMessageBox(window, {
    type: "question",
    message: "Connect to a different PodList server?",
    detail:
      "Each server keeps its own Library on this Mac. Switching back later picks up where you left off.",
    buttons: ["Change Server…", "Cancel"],
    defaultId: 0,
    cancelId: 1
  })
  if (response === 0 && source === window && !source.isDestroyed()) await showSetup(source)
}

const menu = (): MenuItemConstructorOptions[] => [
  {
    role: "appMenu",
    submenu: [
      { role: "about" },
      { type: "separator" },
      { label: "Settings…", accelerator: "CmdOrCtrl+,", click: () => goTo("/settings") },
      { type: "separator" },
      {
        label: "Devices…",
        enabled: !!serverUrl() && !hiddenWindow,
        click: () => void showDevices()
      },
      { label: "Change Server…", enabled: !hiddenWindow, click: () => void changeServer() },
      { type: "separator" },
      { role: "services" },
      { type: "separator" },
      { role: "hide" },
      { role: "hideOthers" },
      { role: "unhide" },
      { type: "separator" },
      { role: "quit" }
    ]
  },
  {
    label: "File",
    submenu: [
      {
        label: "New Playlist…",
        accelerator: "Shift+CmdOrCtrl+N",
        click: () => sendCommand("newPlaylist")
      },
      { label: "New View", accelerator: "CmdOrCtrl+N", click: () => sendCommand("newView") },
      {
        label: "Add Podcasts…",
        accelerator: "Shift+CmdOrCtrl+A",
        click: () => goTo("/library?add=true")
      },
      { label: "Import OPML…", enabled: !hiddenWindow, click: () => void chooseNativeOpml() },
      { type: "separator" },
      { role: "close", label: "Close Window" },
      ...(process.platform !== "darwin"
        ? [{ type: "separator" } as const, { role: "quit", label: "Exit" } as const]
        : [])
    ]
  },
  {
    label: "Edit",
    submenu: [
      {
        id: "undo",
        label: undoLabels.undo ? `Undo “${inner(undoLabels.undo)}”` : "Undo",
        enabled: undoLabels.editing || undoLabels.undo !== null,
        accelerator: "CmdOrCtrl+Z",
        click: () => {
          if (window) void undo(window, false)
        }
      },
      {
        id: "redo",
        label: undoLabels.redo ? `Redo “${inner(undoLabels.redo)}”` : "Redo",
        enabled: undoLabels.editing || undoLabels.redo !== null,
        accelerator: "Shift+CmdOrCtrl+Z",
        click: () => {
          if (window) void undo(window, true)
        }
      },
      { type: "separator" },
      {
        id: "show-restored",
        label: "Show Restored Entries",
        enabled: canShowRestoredEntries,
        click: () => sendCommand("showRestoredEntries")
      },
      { type: "separator" },
      { role: "cut" },
      { role: "copy" },
      { role: "paste" },
      { role: "selectAll" },
      { type: "separator" },
      // A Mac app's Find: here it searches the Library.
      { label: "Find…", accelerator: "CmdOrCtrl+F", click: () => sendCommand("find") }
    ]
  },
  {
    label: "View",
    submenu: [
      {
        id: "toggle-sidebar",
        label: paneMenu.sidebar ? "Hide Sidebar" : "Show Sidebar",
        accelerator: process.platform === "darwin" ? "Control+Command+S" : "Control+Shift+S",
        click: () => sendCommand("toggleSidebar")
      },
      {
        id: "toggle-inspector",
        label: paneMenu.inspector ? "Hide Inspector" : "Show Inspector",
        accelerator: "Alt+CmdOrCtrl+I",
        enabled: paneMenu.canToggle,
        click: () => sendCommand("toggleInspector")
      },
      { type: "separator" },
      { label: "Listening Stats", click: () => goTo("/listening-stats") },
      { type: "separator" },
      { role: "resetZoom" },
      { role: "zoomIn" },
      { role: "zoomOut" },
      { type: "separator" },
      { role: "togglefullscreen" },
      // Reload and the developer tools only when run from source.
      ...(app.isPackaged
        ? []
        : [
            { type: "separator" } as const,
            { role: "reload" } as const,
            { role: "toggleDevTools", accelerator: "CmdOrCtrl+Shift+I" } as const
          ])
    ]
  },
  {
    label: "Saved Views",
    submenu: [
      { label: "New View…", click: () => sendCommand("newView") },
      {
        id: "open-created-view",
        label: "Open Created View",
        enabled: canOpenCreatedView,
        click: () => sendCommand("openCreatedView")
      }
    ]
  },
  {
    label: "Podcast",
    submenu: [
      {
        id: "refresh-feeds",
        label: "Refresh All Feeds",
        enabled: !refreshingFeeds,
        click: () => sendCommand("refreshFeeds")
      },
      {
        id: "cancel-feed-refresh",
        label: "Cancel Feed Refresh",
        enabled: refreshingFeeds,
        click: () => sendCommand("cancelFeedRefresh")
      }
    ]
  },
  {
    label: "Controls",
    submenu: [
      // Space is the web app's own key; shown here, not taken from text fields.
      {
        id: "play-pause",
        label: "Play/Pause",
        accelerator: "Space",
        registerAccelerator: false,
        click: () => sendControl("toggle")
      },
      {
        id: "stop",
        label: "Stop",
        accelerator: "CmdOrCtrl+.",
        registerAccelerator: false,
        click: () => sendControl("stop")
      },
      { type: "separator" },
      // ⌘← ⌘→ (and with ⌥) move the caret in text fields, so the page takes them only
      // outside fields (BROWSER-07); the menu shows them without claiming the keys.
      {
        label: "Back 15 Seconds",
        accelerator: "CmdOrCtrl+Left",
        registerAccelerator: false,
        click: () => sendControl("back")
      },
      {
        label: "Forward 30 Seconds",
        accelerator: "CmdOrCtrl+Right",
        registerAccelerator: false,
        click: () => sendControl("forward")
      },
      { type: "separator" },
      {
        label: "Previous Chapter",
        accelerator: "Alt+CmdOrCtrl+Left",
        registerAccelerator: false,
        click: () => sendControl("previousChapter")
      },
      {
        label: "Next Chapter",
        accelerator: "Alt+CmdOrCtrl+Right",
        registerAccelerator: false,
        click: () => sendControl("nextChapter")
      },
      { type: "separator" },
      {
        label: "Playback Speed",
        submenu: [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3].map((speed) => ({
          label: `${speed}×`,
          click: () => sendControl(`speed:${speed}`)
        }))
      },
      {
        label: "Sleep Timer",
        submenu: [
          ...[5, 10, 15, 30, 45, 60, 90, 120].map((minutes) => ({
            label: `In ${minutes} Minutes`,
            click: () => sendControl(`sleep:${minutes}`)
          })),
          { type: "separator" },
          { label: "End of Episode", click: () => sendControl("sleep:episode") },
          { label: "End of Chapter", click: () => sendControl("sleep:chapter") },
          { label: "Turn Off", click: () => sendControl("sleep:off") }
        ]
      },
      { label: "Now Playing", click: () => sendControl("nowPlaying") }
    ]
  },
  {
    label: "Go",
    submenu: [
      { label: "Views", accelerator: "CmdOrCtrl+1", click: () => goTo("/views") },
      { label: "Playlists", accelerator: "CmdOrCtrl+2", click: () => goTo("/playlists") },
      { label: "Library", accelerator: "CmdOrCtrl+3", click: () => goTo("/library") },
      { label: "Search", accelerator: "CmdOrCtrl+K", click: () => goTo("/search") },
      { type: "separator" },
      {
        label: "Back",
        accelerator: "CmdOrCtrl+[",
        click: () => {
          if (window) goBack(window)
        }
      },
      {
        label: "Forward",
        accelerator: "CmdOrCtrl+]",
        click: () => {
          if (window) goForward(window)
        }
      }
    ]
  },
  { role: "windowMenu" },
  {
    role: "help",
    submenu: [
      { label: "Getting Started", click: () => sendCommand("gettingStarted") },
      {
        label: "Keyboard Shortcuts",
        accelerator: "CmdOrCtrl+/",
        click: () =>
          void window?.webContents.executeJavaScript(
            `document.dispatchEvent(new CustomEvent("podlist:shortcuts"))`
          )
      }
    ]
  }
]

// One window, one owner of the local database: a second launch focuses the first.
if (!app.requestSingleInstanceLock()) {
  app.quit()
} else {
  for (const arg of process.argv.slice(1)) receiveArgument(arg)
  app.on("open-url", (event, url) => {
    event.preventDefault()
    receiveLink(url)
    showLibrary()
  })
  app.on("open-file", (event, file) => {
    const path = opmlPath(file)
    if (!path) return
    event.preventDefault()
    receiveOpml(path)
    showLibrary()
  })
  app.on("second-instance", (_event, argv) => {
    for (const arg of argv.slice(1)) receiveArgument(arg)
    showLibrary()
  })
  void app.whenReady().then(async () => {
    config = await loadConfig()
    if (app.isPackaged && !hiddenWindow && !process.env.PODLIST_USER_DATA) {
      if (process.platform === "win32") app.setAsDefaultProtocolClient("podlist")
      void registerDesktopAssociations()
        .then(() => {
          if (process.platform === "linux" && !app.isDefaultProtocolClient("podlist"))
            app.setAsDefaultProtocolClient("podlist")
        })
        .catch((error) => console.warn("Could not register PodList file associations.", error))
    }
    ipcMain.handle("podlist:take-opml", async (event) => {
      if (!trustedAutomation(event)) return []
      let budget = opmlByteLimit
      const files: OpenedOpml[] = []
      for (const path of pendingOpml.splice(0)) {
        const file = await readOpmlFile(path, budget)
        if ("bytes" in file) budget -= file.bytes.byteLength
        files.push(file)
      }
      return files
    })
    ipcMain.handle("podlist:take-links", (event) =>
      trustedAutomation(event) ? pendingLinks.splice(0) : []
    )
    ipcMain.handle("podlist:automation-status", (event) => {
      if (!trustedAutomation(event)) throw new Error("Unavailable outside PodList.")
      return automationStatus()
    })
    ipcMain.handle("podlist:automation-enabled", async (event, enabled: unknown) => {
      if (!trustedAutomation(event) || typeof enabled !== "boolean")
        throw new Error("Invalid MCP setting.")
      await updateConfig((previous) => ({ ...previous, mcpEnabled: enabled }))
      try {
        await automation.setEnabled(enabled)
      } catch (e) {
        automation.error = e instanceof Error ? e.message : String(e)
      }
      return automationStatus()
    })
    ipcMain.on("podlist:automation-ready", (event, ready: unknown) => {
      if (trustedAutomation(event)) automationReady = ready === true
    })
    ipcMain.on("podlist:automation-reply", (event, id: number, value: unknown, error: unknown) => {
      const call = calls.get(id)
      if (!trustedAutomation(event) || !call || call.contents !== event.sender) return
      calls.delete(id)
      if (typeof error === "string") call.reject(new Error(error))
      else call.resolve(value)
    })
    try {
      await automation.setEnabled(readConfig().mcpEnabled === true)
    } catch (e) {
      automation.error = e instanceof Error ? e.message : String(e)
    }
    const savedAppearance = readConfig().appearance
    if (savedAppearance === "dark" || savedAppearance === "light")
      nativeTheme.themeSource = savedAppearance
    ipcMain.handle("podlist:appearance", (event) => {
      if (!trustedAutomation(event)) throw new Error("Unavailable outside PodList.")
      return nativeTheme.themeSource
    })
    ipcMain.handle("podlist:set-appearance", async (event, appearance: unknown) => {
      if (
        !trustedAutomation(event) ||
        (appearance !== "system" && appearance !== "dark" && appearance !== "light")
      )
        throw new Error("Invalid Appearance setting.")
      await updateConfig((previous) => ({ ...previous, appearance }))
      nativeTheme.themeSource = appearance
    })
    let lastMenuLabels: {
      undo: string
      redo: string
      sidebar: string
      inspector: string
    } | null = null
    let menuInstalled = false
    const updateMenu = () => {
      const nextLabels = {
        undo: undoLabels.undo ? `Undo “${inner(undoLabels.undo)}”` : "Undo",
        redo: undoLabels.redo ? `Redo “${inner(undoLabels.redo)}”` : "Redo",
        sidebar: paneMenu.sidebar ? "Hide Sidebar" : "Show Sidebar",
        inspector: paneMenu.inspector ? "Hide Inspector" : "Show Inspector"
      }
      const existing = Menu.getApplicationMenu()
      const labelsChanged =
        lastMenuLabels === null ||
        nextLabels.undo !== lastMenuLabels.undo ||
        nextLabels.redo !== lastMenuLabels.redo ||
        nextLabels.sidebar !== lastMenuLabels.sidebar ||
        nextLabels.inspector !== lastMenuLabels.inspector

      // Always install PodList's application menu on the first call (Windows/Linux start
      // with Electron's default non-null menu). On macOS, rebuild when dynamic labels change;
      // otherwise mutate enabled/label flags in-place.
      if (!menuInstalled || existing === null || (process.platform === "darwin" && labelsChanged)) {
        Menu.setApplicationMenu(Menu.buildFromTemplate(hiddenWindow ? hiddenMenu(menu()) : menu()))
        menuInstalled = true
        lastMenuLabels = nextLabels
        return
      }

      const setEnabled = (id: string, enabled: boolean) => {
        const item = existing.getMenuItemById(id)
        if (item && item.enabled !== enabled) item.enabled = enabled
      }
      const setLabel = (id: string, label: string) => {
        const item = existing.getMenuItemById(id)
        if (item && item.label !== label) item.label = label
      }

      setEnabled("undo", undoLabels.editing || undoLabels.undo !== null)
      setEnabled("redo", undoLabels.editing || undoLabels.redo !== null)
      setEnabled("show-restored", canShowRestoredEntries)
      setEnabled("toggle-inspector", paneMenu.canToggle)
      setEnabled("open-created-view", canOpenCreatedView)
      setEnabled("refresh-feeds", !refreshingFeeds)
      setEnabled("cancel-feed-refresh", refreshingFeeds)
      if (labelsChanged) {
        setLabel("undo", nextLabels.undo)
        setLabel("redo", nextLabels.redo)
        setLabel("toggle-sidebar", nextLabels.sidebar)
        setLabel("toggle-inspector", nextLabels.inspector)
        lastMenuLabels = nextLabels
      }
    }
    updateMenu()
    ipcMain.handle("podlist:connect", (event, address: unknown) => {
      if (
        !trustedSetup(event) ||
        typeof address !== "string" ||
        process.env.PODLIST_URL !== undefined
      )
        throw new Error("Connection is unavailable here.")
      return connect(address)
    })
    ipcMain.handle("podlist:server", (event) => {
      if (!trustedSetup(event) && !trustedAutomation(event))
        throw new Error("Unavailable outside PodList.")
      return serverUrl() ?? null
    })
    ipcMain.handle("podlist:setup", (event) => {
      if (!trustedSetup(event)) throw new Error("Connection is unavailable here.")
      const config = readConfig()
      return {
        current: serverUrl() ?? null,
        last: config.lastServer ?? null,
        active: hasLibrary(),
        mac: process.platform === "darwin"
      }
    })
    ipcMain.handle("podlist:cancel", async (event) => {
      if (!trustedSetup(event) || !hasLibrary() || checkingServer) return
      await window?.loadURL(`${appOrigin}/`)
    })
    ipcMain.handle("podlist:bring-over-offer", (event) => {
      const address = serverUrl()
      if (!trustedAutomation(event) || !address) return null
      return { address, automatic: readConfig().bringOverOffer === address }
    })
    ipcMain.handle("podlist:dismiss-bring-over-offer", async (event) => {
      if (!trustedAutomation(event)) return
      await updateConfig((previous) =>
        previous.bringOverOffer === serverUrl(previous)
          ? { ...previous, bringOverOffer: null }
          : previous
      )
    })
    ipcMain.handle("podlist:bring-over-snapshot", (event) => {
      if (!trustedAutomation(event) || !serverUrl() || !readConfig().standaloneCreated) return null
      return bringOverSource.snapshot()
    })
    ipcMain.handle("podlist:close-bring-over-source", (event) => {
      if (trustedAutomation(event)) bringOverSource.close()
    })
    ipcMain.handle("podlist:start-standalone", async (event) => {
      if (!trustedSetup(event) || checkingServer || process.env.PODLIST_URL !== undefined)
        throw new Error("Could not open the Standalone Library.")
      if (standaloneSelected()) return window?.loadURL(`${appOrigin}/`)
      await updateConfig(({ serverUrl: previous, ...saved }) => ({
        ...saved,
        standalone: true,
        standaloneCreated: true,
        ...(previous ? { lastServer: previous } : {})
      }))
      reopen()
    })
    ipcMain.handle("podlist:connection-settings", (event) => {
      if (!trustedAutomation(event)) throw new Error("Unavailable outside PodList.")
      return { address: serverUrl() ?? null, managed: process.env.PODLIST_URL !== undefined }
    })
    ipcMain.handle("podlist:change-server", async (event) => {
      if (!trustedAutomation(event) || process.env.PODLIST_URL !== undefined) return
      await showSetup()
    })
    ipcMain.handle("podlist:disconnect", async (event) => {
      if (!trustedAutomation(event) || process.env.PODLIST_URL !== undefined) return
      const source = window
      await flushPlayback(source)
      if (source !== window || source?.isDestroyed()) return
      await updateConfig(({ serverUrl: previous, ...saved }) => ({
        ...saved,
        ...(previous ? { lastServer: previous } : {})
      }))
      reopen()
    })
    ipcMain.on("podlist:feed-refresh", (event, running: unknown) => {
      if (!trustedAutomation(event) || typeof running !== "boolean" || running === refreshingFeeds)
        return
      refreshingFeeds = running
      updateMenu()
    })
    ipcMain.on("podlist:created-view", (event, available: unknown) => {
      if (
        !trustedAutomation(event) ||
        typeof available !== "boolean" ||
        available === canOpenCreatedView
      )
        return
      canOpenCreatedView = available
      updateMenu()
    })
    ipcMain.on("podlist:restored-entries", (event, available: unknown) => {
      if (
        !trustedAutomation(event) ||
        typeof available !== "boolean" ||
        available === canShowRestoredEntries
      )
        return
      canShowRestoredEntries = available
      updateMenu()
    })
    ipcMain.on("podlist:undo-redo", (event, undoStep: unknown, redoStep: unknown, editing) => {
      if (!trustedAutomation(event)) return
      const next = {
        undo: typeof undoStep === "string" ? undoStep : null,
        redo: typeof redoStep === "string" ? redoStep : null,
        editing: editing === true
      }
      if (
        next.undo === undoLabels.undo &&
        next.redo === undoLabels.redo &&
        next.editing === undoLabels.editing
      )
        return
      Object.assign(undoLabels, next)
      updateMenu()
    })
    ipcMain.on(
      "podlist:pane-menu",
      (event, sidebar: unknown, inspector: unknown, canToggle: unknown) => {
        if (!trustedAutomation(event)) return
        if (
          typeof sidebar !== "boolean" ||
          typeof inspector !== "boolean" ||
          typeof canToggle !== "boolean"
        )
          return
        if (
          paneMenu.sidebar === sidebar &&
          paneMenu.inspector === inspector &&
          paneMenu.canToggle === canToggle
        )
          return
        Object.assign(paneMenu, { sidebar, inspector, canToggle })
        updateMenu()
      }
    )
    configLoaded = true
    createWindow()
    app.on("activate", () => {
      if (hiddenWindow) return
      if (BrowserWindow.getAllWindows().length === 0) createWindow()
      else window?.show()
    })
  })
  app.on("window-all-closed", () => {
    if (process.platform !== "darwin") app.quit()
  })
}

app.on("before-quit", (event) => {
  if (canQuit) return
  event.preventDefault()
  if (quitting) return
  quitting = true
  bringOverSource.close()
  for (const call of calls.values()) call.reject(new Error("PodList is quitting."))
  calls.clear()
  const bounds = window?.getBounds()
  const saveBounds = bounds
    ? updateConfig((previous) => ({ ...previous, bounds })).catch(reportConfigError)
    : configWrites
  void Promise.allSettled([
    flushPlayback(),
    automation.stop(),
    saveBounds,
    standaloneArtworkCache.flush?.()
  ]).then(() => {
    canQuit = true
    app.quit()
  })
})

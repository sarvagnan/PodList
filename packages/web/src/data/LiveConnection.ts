import type { PlayingLink } from "../platform/Playing.ts"

/** Without a word from the server for this long, the connection may be dead. */
const quiet = 20_000

export interface Cursors {
  readonly state: number
  readonly library: number
}
/** A socket per tab. Its first message catches up missed cursors. Poll while
 * disconnected, retry sockets, and stop every timer and listener on disposal. */
export class LiveConnection {
  private socket: WebSocket | undefined
  private stopped = false
  private connected = false
  private pollInFlight = false
  private pollCatchup = true
  private pollTimer: ReturnType<typeof setTimeout> | undefined
  private reconnectTimer: ReturnType<typeof setTimeout> | undefined
  private heartbeat: ReturnType<typeof setTimeout> | undefined
  private closed: (() => void) | undefined
  private heardAt = 0
  private wait = 1_000
  private readonly origin: string
  private readonly cursors: () => Cursors
  private readonly notify: (cursors: Cursors, reset: boolean, connected: boolean) => void
  private readonly poll: () => Promise<Cursors>
  private readonly failed: (error: unknown) => void
  private readonly playing: PlayingLink | undefined
  constructor(
    origin: string,
    cursors: () => Cursors,
    notify: (cursors: Cursors, reset: boolean, connected: boolean) => void,
    poll: () => Promise<Cursors>,
    failed: (error: unknown) => void,
    playing?: PlayingLink
  ) {
    this.origin = origin
    this.cursors = cursors
    this.notify = notify
    this.poll = poll
    this.failed = failed
    this.playing = playing
    playing?.onWanted(() => {
      this.wake()
    })
  }
  get isConnected() {
    return this.connected
  }
  checkNow() {
    if (this.stopped || this.connected) return
    this.pollOnce()
  }
  start() {
    this.connect()
  }
  stop() {
    this.stopped = true
    clearTimeout(this.pollTimer)
    clearTimeout(this.reconnectTimer)
    clearTimeout(this.heartbeat)
    this.socket?.close()
  }
  private connect() {
    if (this.stopped) return
    const url = new URL("/api/live", this.origin)
    url.protocol = url.protocol === "https:" ? "wss:" : "ws:"
    const cursors = this.cursors()
    url.search = new URLSearchParams({
      state: String(cursors.state),
      library: String(cursors.library),
      ...this.playing?.query
    }).toString()
    let first = true
    this.heardAt = Date.now()
    try {
      const socket = new WebSocket(url)
      this.socket = socket
      const armHeartbeat = (timeout = 35_000) => {
        clearTimeout(this.heartbeat)
        this.heartbeat = setTimeout(() => socket.close(), timeout)
      }
      // Also detect a connection that never finishes opening.
      armHeartbeat(5_000)
      socket.onmessage = (event) => {
        try {
          const message = JSON.parse(event.data)
          this.heardAt = Date.now()
          if (this.playing && message._tag !== undefined) {
            // Others are from a later version.
            if (message._tag === "Playing") this.playing.received(message)
            return
          }
          if (
            !Number.isSafeInteger(message.state) ||
            message.state < 0 ||
            !Number.isSafeInteger(message.library) ||
            message.library < 0 ||
            typeof message.reset !== "boolean"
          )
            throw new Error("Invalid live notification")
          if (!this.connected) this.playing?.connected()
          this.connected = true
          this.wait = 1_000
          armHeartbeat()
          clearTimeout(this.pollTimer)
          this.notify(message, message.reset, first)
          first = false
        } catch {
          socket.close()
        }
      }
      socket.onerror = () => socket.close()
      this.closed = socket.onclose = () => {
        clearTimeout(this.heartbeat)
        if (this.connected) this.playing?.disconnected()
        if (this.stopped) return
        this.connected = false
        this.pollCatchup = true
        this.pollOnce()
        this.connectLater()
      }
    } catch {
      this.pollOnce()
      this.connectLater()
    }
  }
  private connectLater() {
    clearTimeout(this.reconnectTimer)
    // Another Device waits for this one to come back, but not all at once after a restart.
    const wait = this.playing ? this.wait * (0.5 + Math.random() / 2) : 10_000
    this.wait = Math.min(this.wait * 2, 30_000)
    this.reconnectTimer = setTimeout(() => this.connect(), wait)
  }
  /** Someone looks at the app or presses Play, so don't wait for a dead connection to break. */
  private wake() {
    if (this.stopped || this.socket === undefined) return
    if (Date.now() - this.heardAt < (this.connected ? quiet : 5_000)) return
    // What the old one still says must not be taken for the new one.
    const old = this.socket
    old.onmessage = null
    old.onclose = null
    old.onerror = null
    old.close()
    if (this.connected) this.closed?.()
    this.wait = 1_000
    clearTimeout(this.reconnectTimer)
    this.connect()
  }
  private pollOnce() {
    if (this.stopped || this.connected || this.pollInFlight) return
    this.pollInFlight = true
    clearTimeout(this.pollTimer)
    void this.poll()
      .then((cursors) => {
        if (!this.stopped && !this.connected) {
          this.notify(cursors, false, this.pollCatchup)
          this.pollCatchup = false
        }
      })
      .catch((error) => {
        if (!this.stopped && !this.connected) this.failed(error)
      })
      .finally(() => {
        this.pollInFlight = false
        if (!this.stopped && !this.connected)
          this.pollTimer = setTimeout(() => this.pollOnce(), 5_000)
      })
  }
}

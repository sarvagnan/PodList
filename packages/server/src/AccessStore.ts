import { createHash, randomBytes, randomInt, randomUUID } from "node:crypto"
import { chmodSync, existsSync, readFileSync, unlinkSync, writeFileSync } from "node:fs"
import { DatabaseSync } from "node:sqlite"

const digest = (value: string) => createHash("sha256").update(value).digest("hex")
const secret = () => randomBytes(32).toString("base64url")
const alphabet = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ"
const code = () => Array.from({ length: 12 }, () => alphabet[randomInt(alphabet.length)]).join("")
const normalize = (value: string) => value.trim().replace(/[ -]/g, "").toUpperCase()
const label = (value: unknown) => (typeof value === "string" ? value.trim().slice(0, 64) : "")
export class AccessError extends Error {
  readonly status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}
export type Device = { id: string; name: string; admin: number; seen: number }
type Grant = { id: string; issuer: string; admin: number; expires: number; origin: string }
const badCode = () => new AccessError(403, "The code is incorrect, expired or already used.")

// This database never enters Library sync, OPML or the Library backup. A restored
// Library on another machine starts locked and has to enroll its own clients.
export class AccessStore {
  private readonly db: DatabaseSync
  readonly setupPath: string
  readonly id: string
  private failures: number[] = []
  readonly now: () => number
  readonly revoked: (id: string) => void
  constructor(path: string, revoked: (id: string) => void = () => {}, now = Date.now) {
    this.now = now
    this.revoked = revoked
    this.setupPath = path + ".setup"
    this.db = new DatabaseSync(path)
    chmodSync(path, 0o600)
    this.db.exec(`
      PRAGMA foreign_keys=ON;
      PRAGMA busy_timeout=5000;
      CREATE TABLE IF NOT EXISTS config (id TEXT PRIMARY KEY, value TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS device (
        id TEXT PRIMARY KEY, token TEXT UNIQUE NOT NULL, name TEXT NOT NULL,
        admin INTEGER NOT NULL, seen INTEGER NOT NULL);
      CREATE TABLE IF NOT EXISTS invitation (
        id TEXT PRIMARY KEY, code TEXT UNIQUE NOT NULL, admin INTEGER NOT NULL,
        issuer TEXT NOT NULL REFERENCES device(id) ON DELETE CASCADE,
        expires INTEGER NOT NULL, origin TEXT NOT NULL);
    `)
    this.db.prepare("INSERT OR IGNORE INTO config VALUES ('id',?)").run(randomUUID())
    this.id = this.get("id")
    if (!this.claimed) this.ensureSetup()
  }
  close() {
    this.db.close()
  }
  private get(key: string) {
    return String(this.db.prepare("SELECT value FROM config WHERE id=?").get(key)?.value ?? "")
  }
  private put(key: string, value: string) {
    this.db.prepare("INSERT OR REPLACE INTO config VALUES (?,?)").run(key, value)
  }
  get claimed() {
    return !!this.db.prepare("SELECT 1 FROM device LIMIT 1").get()
  }
  get name() {
    return this.get("name") || "PodList"
  }
  rename(name: unknown) {
    if (!label(name)) throw new AccessError(400, "Enter a server name.")
    this.put("name", label(name))
  }
  private ensureSetup() {
    if (!existsSync(this.setupPath))
      writeFileSync(this.setupPath, code() + code() + "\n", { flag: "wx", mode: 0o600 })
    chmodSync(this.setupPath, 0o600)
    const value = readFileSync(this.setupPath, "utf8").trim()
    if (value.length !== 24) throw new Error("Invalid owner setup file")
    this.put("setup", digest(value))
  }
  private transaction<T>(work: () => T): T {
    this.db.exec("BEGIN IMMEDIATE")
    try {
      const result = work()
      this.db.exec("COMMIT")
      return result
    } catch (error) {
      this.db.exec("ROLLBACK")
      throw error
    }
  }
  // Emergency console command. Stop the service first, then issue a new setup code.
  reset() {
    if (existsSync(this.setupPath)) unlinkSync(this.setupPath)
    this.transaction(() => {
      this.db.exec("DELETE FROM device; DELETE FROM config WHERE id='recovery'")
      this.ensureSetup()
    })
  }
  device(id: string) {
    return this.db.prepare("SELECT id,name,admin,seen FROM device WHERE id=?").get(id) as
      | Device
      | undefined
  }
  authenticate(token: string) {
    if (!token) return
    const device = this.db
      .prepare("SELECT id,name,admin,seen FROM device WHERE token=?")
      .get(digest(token)) as Device | undefined
    if (device && device.seen < this.now() - 60000)
      this.db.prepare("UPDATE device SET seen=? WHERE id=?").run(this.now(), device.id)
    return device
  }
  private prune() {
    this.db.prepare("DELETE FROM invitation WHERE expires<=?").run(this.now())
  }
  list() {
    this.prune()
    return {
      devices: this.db.prepare("SELECT id,name,admin,seen FROM device ORDER BY seen DESC").all(),
      invitations: this.db
        .prepare("SELECT id,admin,expires,issuer FROM invitation ORDER BY expires")
        .all()
    }
  }
  invite(issuer: string, admin: boolean, origin: string) {
    this.prune()
    if (!this.device(issuer)?.admin) throw new AccessError(403, "Administrator required.")
    if (Number(this.db.prepare("SELECT COUNT(*) AS n FROM invitation").get()?.n) >= 20)
      throw new AccessError(429, "Cancel an unused link first.")
    const raw = code(),
      id = randomUUID(),
      expires = this.now() + 300000
    this.db
      .prepare("INSERT INTO invitation VALUES (?,?,?,?,?,?)")
      .run(id, digest(raw), Number(admin), issuer, expires, origin)
    return { code: raw.match(/.{4}/g)!.join("-"), id, expires }
  }
  private rateLimit() {
    this.failures = this.failures.filter((t) => t > this.now() - 60000)
    if (this.failures.length >= 12)
      throw new AccessError(429, "Too many attempts. Wait one minute and retry.")
    this.failures.push(this.now())
  }
  pair(input: { code: string; name: string; origin: string; owner: boolean; recovery: boolean }) {
    const hash = digest(normalize(input.code))
    const revoked: string[] = []
    if (!input.owner) this.rateLimit()
    const result = this.transaction(() => {
      let admin = 1
      if (input.recovery) {
        if (hash !== this.get("recovery")) throw badCode()
        for (const row of this.db.prepare("SELECT id FROM device").all())
          revoked.push(String(row.id))
        this.db.exec("DELETE FROM device; DELETE FROM config WHERE id='recovery'")
      } else if (!this.claimed) {
        if (!input.owner && hash !== this.get("setup")) throw badCode()
        this.db.exec("DELETE FROM config WHERE id='setup'")
      } else {
        if (input.owner) throw badCode()
        const grant = this.db
          .prepare("DELETE FROM invitation WHERE code=? AND expires>? AND origin=? RETURNING *")
          .get(hash, this.now(), input.origin) as Grant | undefined
        if (!grant || !this.device(grant.issuer)?.admin) throw badCode()
        admin = grant.admin
      }
      const token = secret(),
        id = randomUUID()
      this.db
        .prepare("INSERT INTO device VALUES (?,?,?,?,?)")
        .run(id, digest(token), label(input.name) || "Device", admin, this.now())
      return { token, id }
    })
    if (!input.owner) this.failures.pop()
    for (const id of revoked) this.revoked(id)
    if (existsSync(this.setupPath)) unlinkSync(this.setupPath)
    return result
  }
  cancel(id: string) {
    this.db.prepare("DELETE FROM invitation WHERE id=?").run(id)
  }
  remove(id: string, demote = false) {
    this.transaction(() => {
      if (
        this.device(id)?.admin &&
        !this.db.prepare("SELECT 1 FROM device WHERE admin=1 AND id<>?").get(id)
      )
        throw new AccessError(409, "Add another administrator before removing the last one.")
      if (demote) {
        this.db.prepare("UPDATE device SET admin=0 WHERE id=?").run(id)
        this.db.prepare("DELETE FROM invitation WHERE issuer=?").run(id)
      } else this.db.prepare("DELETE FROM device WHERE id=?").run(id)
    })
    if (!demote) this.revoked(id)
  }
  role(id: string, admin: boolean) {
    if (admin) this.db.prepare("UPDATE device SET admin=1 WHERE id=?").run(id)
    else this.remove(id, true)
  }
  recovery() {
    const raw = code() + code() + code()
    this.put("recovery", digest(raw))
    return raw.match(/.{4}/g)!.join("-")
  }
}

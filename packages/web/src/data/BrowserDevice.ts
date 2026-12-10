/** Only identity and the next sequence are durable. Never store edits here.
 * IndexedDB read/write transactions serialize across connections and browser tabs.
 * Committing allocation before returning also makes a tab crash leave only a gap. */
export interface BrowserProfile {
  readonly id: string
  readonly registeredAt: number
  readonly nextSequence: number
}

export class BrowserDevice {
  private readonly db: IDBDatabase
  private constructor(db: IDBDatabase) {
    this.db = db
  }

  static open(name = "podlist-web-profile"): Promise<BrowserDevice> {
    return new Promise((resolve, reject) => {
      const request = indexedDB.open(name, 1)
      request.onupgradeneeded = () => request.result.createObjectStore("profile")
      request.onerror = () => reject(request.error)
      request.onsuccess = () => resolve(new BrowserDevice(request.result))
    })
  }

  close() {
    this.db.close()
  }

  private registrationKey(deviceId: string, origin: string) {
    return `registered:${deviceId}:${origin}`
  }

  isRegistered(deviceId: string, origin: string): Promise<boolean> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction("profile", "readonly")
      const request = transaction.objectStore("profile").get(this.registrationKey(deviceId, origin))
      request.onsuccess = () => resolve(request.result === true)
      request.onerror = () => reject(request.error)
      transaction.onabort = () =>
        reject(transaction.error ?? new Error("Device registration read failed"))
      transaction.onerror = () => reject(transaction.error)
    })
  }

  markRegistered(deviceId: string, origin: string): Promise<void> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction("profile", "readwrite")
      transaction.objectStore("profile").put(true, this.registrationKey(deviceId, origin))
      transaction.oncomplete = () => resolve()
      transaction.onabort = () =>
        reject(transaction.error ?? new Error("Device registration save failed"))
      transaction.onerror = () => reject(transaction.error)
    })
  }

  clearRegistered(deviceId: string, origin: string): Promise<void> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction("profile", "readwrite")
      transaction.objectStore("profile").delete(this.registrationKey(deviceId, origin))
      transaction.oncomplete = () => resolve()
      transaction.onabort = () =>
        reject(transaction.error ?? new Error("Device registration clear failed"))
      transaction.onerror = () => reject(transaction.error)
    })
  }

  allocate(reserve: boolean): Promise<BrowserProfile> {
    return this.allocateCount(reserve ? 1 : 0)
  }

  allocateCount(count: number): Promise<BrowserProfile> {
    return new Promise((resolve, reject) => {
      const transaction = this.db.transaction("profile", "readwrite")
      const store = transaction.objectStore("profile")
      const request = store.get("device")
      let profile: BrowserProfile
      request.onsuccess = () => {
        profile = request.result ?? {
          id: crypto.randomUUID(),
          registeredAt: Date.now(),
          nextSequence: 0
        }
        if (
          !Number.isSafeInteger(profile.nextSequence) ||
          !Number.isSafeInteger(count) ||
          count < 0 ||
          profile.nextSequence + count >= Number.MAX_SAFE_INTEGER
        ) {
          transaction.abort()
          return
        }
        store.put({ ...profile, nextSequence: profile.nextSequence + count }, "device")
      }
      transaction.oncomplete = () => resolve(profile)
      transaction.onabort = () => reject(transaction.error ?? new Error("Device allocation failed"))
      transaction.onerror = () => reject(transaction.error)
    })
  }
}

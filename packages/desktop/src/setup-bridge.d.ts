declare module "*.wasm?url&no-inline" {
  const src: string
  export default src
}

interface Window {
  readonly podlist: {
    readonly connect: (address: string) => Promise<string | null>
    readonly setup: () => Promise<{
      current: string | null
      last: string | null
      active: boolean
      mac: boolean
    }>
    readonly startStandalone: () => Promise<void>
    readonly cancel: () => Promise<void>
  }
}

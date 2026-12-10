import { readdirSync, readFileSync, writeFileSync } from "node:fs"
import { extname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { brotliCompressSync, constants as zlibConstants, gzipSync } from "node:zlib"
import tailwindcss from "@tailwindcss/vite"
import { tanstackRouter } from "@tanstack/router-plugin/vite"
import react from "@vitejs/plugin-react"
import { defineConfig, type Plugin } from "vite"

const compressibleExtensions = new Set([
  ".js",
  ".css",
  ".html",
  ".svg",
  ".json",
  ".wasm",
  ".webmanifest"
])
const minPrecompressBytes = 512

function walkFiles(dir: string): Array<string> {
  const files: Array<string> = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const fullPath = join(dir, entry.name)
    if (entry.isDirectory()) files.push(...walkFiles(fullPath))
    else if (entry.isFile()) files.push(fullPath)
  }
  return files
}

function precompressAssets(): Plugin {
  let outDir = ""
  return {
    name: "precompress-assets",
    apply: "build",
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir)
    },
    closeBundle() {
      if (!outDir) return
      for (const filePath of walkFiles(outDir)) {
        const extension = extname(filePath).toLowerCase()
        if (!compressibleExtensions.has(extension)) continue
        const raw = readFileSync(filePath)
        if (raw.byteLength < minPrecompressBytes) continue
        const br = brotliCompressSync(raw, {
          params: {
            [zlibConstants.BROTLI_PARAM_MODE]:
              extension === ".wasm"
                ? zlibConstants.BROTLI_MODE_GENERIC
                : zlibConstants.BROTLI_MODE_TEXT,
            [zlibConstants.BROTLI_PARAM_QUALITY]: 11,
            [zlibConstants.BROTLI_PARAM_SIZE_HINT]: raw.byteLength
          }
        })
        if (br.byteLength < raw.byteLength) writeFileSync(`${filePath}.br`, br)
        const gz = gzipSync(raw, { level: 9 })
        if (gz.byteLength < raw.byteLength) writeFileSync(`${filePath}.gz`, gz)
      }
    }
  }
}

const isSqlModule = (id: string) =>
  /node_modules[\\/](?:@effect[\\/]sql|@effect[\\/]wa-sqlite)/.test(id) ||
  /node_modules[\\/]effect[\\/].*[\\/]sql(?:[\\/]|\.[mc]?js$)/.test(id)

export default defineConfig(({ mode }) => ({
  plugins: [
    tanstackRouter({ target: "react", autoCodeSplitting: true }),
    react(),
    tailwindcss(),
    ...(mode === "desktop"
      ? []
      : [
          {
            name: "retire-pwa",
            generateBundle() {
              this.emitFile({
                type: "asset",
                fileName: "sw.js",
                source: `// Wait for old controlled pages to close before activating. skipWaiting would
// trigger the old vite-pwa autoUpdate listener to reload and lose its JS tail.
// Then pass through to the network; the new page carries over local changes
// before unregistering and clearing caches.
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));`
              })
            }
          } satisfies Plugin,
          precompressAssets()
        ])
  ],
  build: {
    outDir: mode === "desktop" ? "dist-desktop" : "dist",
    rolldownOptions: {
      treeshake: {
        moduleSideEffects(id) {
          // @podlist/domain is a pure platform-free barrel (ADR 0007). Marking its modules
          // and saxes side-effect-free keeps effect/sql (Sql.ts) and XML parsing (Opml.ts)
          // out of the cold web entry chunk when only pure domain schemas/rules are imported.
          if (
            /packages[\\/]domain[\\/]src[\\/]/.test(id) ||
            /node_modules[\\/]saxes[\\/]/.test(id)
          ) {
            return false
          }
          return undefined
        }
      },
      output: {
        codeSplitting: {
          includeDependenciesRecursively: false,
          groups: [
            {
              name: "effect-sql",
              priority: 50,
              test: isSqlModule
            },
            {
              name: "vendor-react",
              priority: 40,
              test: /node_modules[\\/](?:react|react-dom|scheduler)[\\/]/
            },
            {
              name: "vendor-tanstack",
              priority: 30,
              test: /node_modules[\\/](?:@tanstack[\\/](?:react-router|router-core|history|react-store|store)|cookie-es|seroval|seroval-plugins|isbot)[\\/]/
            },
            {
              name: "vendor-base-ui",
              priority: 20,
              test: (id) =>
                /node_modules[\\/](?:@base-ui[\\/](?:react|utils)|@floating-ui[\\/]|@babel[\\/]runtime|reselect|use-sync-external-store|tabbable)[\\/]/.test(
                  id
                ) && !/[\\/]drawer[\\/]/.test(id)
            },
            {
              name: "vendor-effect",
              priority: 10,
              test: (id) =>
                !isSqlModule(id) &&
                /node_modules[\\/](?:effect|@effect[\\/]atom-react)[\\/]/.test(id)
            }
          ]
        }
      }
    }
  },
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      "#client": fileURLToPath(
        new URL(
          mode === "desktop" ? "./src/data/DesktopClient.tsx" : "./src/data/WebClient.tsx",
          import.meta.url
        )
      )
    }
  }
}))

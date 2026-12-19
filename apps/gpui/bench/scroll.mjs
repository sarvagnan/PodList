// Runs inside Chromium. The desktop View uses a window virtualizer, loading
// additional rows as the last visible items approach the loaded page boundary.
export async function openCatalogue(count) {
  async function until(f) {
    const stop = performance.now() + 1800000
    while (performance.now() < stop) {
      const value = f()
      if (value) return value
      await new Promise((resolve) => setTimeout(resolve, 50))
    }
    throw new Error("Missing catalogue: " + document.body.innerText.slice(0, 300))
  }
  const link = await until(() => document.querySelector('nav a[href="/views/bench-catalogue"]'))
  link.click()
  await until(() =>
    document
      .querySelector(
        'main [role="grid"][aria-rowcount="' + count + '"] [data-row="0"] [data-cell="title"]'
      )
      ?.textContent.includes("— Episode 1")
  )
}

export async function scrollCatalogue() {
  const grid = document.querySelector('main [role="grid"]')
  const row = (i) => grid.querySelector('[data-row="' + i + '"]')
  const wait = (ms) => new Promise((r) => setTimeout(r, ms))
  const step = row(1).getBoundingClientRect().top - row(0).getBoundingClientRect().top
  const top = row(0).getBoundingClientRect().top + window.scrollY
  const ms = [],
    jumps = []
  for (let i = 8; i <= 200; i += 8) {
    await wait(80)
    const start = performance.now()
    window.scrollTo({ top: top + i * step, behavior: "instant" })
    const ready = (n) => {
      const el = row(n),
        title = el?.querySelector('[data-cell="title"]')
      const box = el?.getBoundingClientRect()
      return (
        box?.width > 0 &&
        box.bottom > 0 &&
        box.top < innerHeight &&
        title?.textContent.trim().endsWith("— Episode " + (n + 1))
      )
    }
    if (!ready(i) || !ready(i + 7))
      await new Promise((resolve, reject) => {
        const check = () => {
          if (!ready(i) || !ready(i + 7)) return
          clearTimeout(timeout)
          observer.disconnect()
          resolve()
        }
        const observer = new MutationObserver(check)
        const timeout = setTimeout(() => {
          observer.disconnect()
          reject(
            new Error(
              JSON.stringify({
                i,
                step,
                top,
                scrollY,
                innerHeight,
                box: row(i)?.getBoundingClientRect(),
                title: row(i)?.textContent,
                rows: [...grid.querySelectorAll("[data-row]")].map((e) => e.dataset.row)
              })
            )
          )
        }, 4000)
        observer.observe(grid, {
          childList: true,
          attributes: true,
          characterData: true,
          subtree: true
        })
        check()
      })
    const elapsed = performance.now() - start
    if (i === 200) jumps.push(elapsed)
    else if (i > 32) ms.push(elapsed)
  }
  return { ms, jumps }
}

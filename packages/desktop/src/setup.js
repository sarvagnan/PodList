// The setup page supplies these elements before loading this script.
const form = /** @type {HTMLFormElement} */ (document.getElementById("form"))
const input = /** @type {HTMLInputElement} */ (document.getElementById("address"))
const error = /** @type {HTMLElement} */ (document.getElementById("error"))
const button = /** @type {HTMLButtonElement} */ (form.querySelector("button"))

// The page's one task is this field, so start there.
input.focus()
const cancel = /** @type {HTMLButtonElement} */ (document.getElementById("cancel"))
const standalone = /** @type {HTMLButtonElement} */ (document.getElementById("standalone"))
window.podlist.setup().then(({ current, last, active, mac }) => {
  if (!input.value) input.value = current ?? last ?? ""
  cancel.hidden = !active
  if (mac) {
    standalone.textContent = "Start on This Mac"
    const welcomeDescription = /** @type {HTMLElement} */ (
      document.getElementById("welcome-description")
    )
    welcomeDescription.textContent = "Your Library, Views and Playlists, together on this Mac."
    const serverDescription = /** @type {HTMLElement} */ (
      document.getElementById("server-description")
    )
    serverDescription.textContent =
      "Enter your PodList server address. Your Library stays available on this Mac when the server is unreachable."
  }
})
cancel.addEventListener("click", () => window.podlist.cancel())
standalone.addEventListener("click", async () => {
  standalone.disabled = true
  button.disabled = true
  error.textContent = ""
  try {
    await window.podlist.startStandalone()
  } catch {
    standalone.disabled = false
    button.disabled = false
    error.textContent = "Could not open the local Library. Try again."
  }
})

form.addEventListener("submit", async (event) => {
  event.preventDefault()
  error.textContent = ""
  button.disabled = true
  cancel.disabled = true
  standalone.disabled = true
  input.readOnly = true
  button.textContent = "Checking…"
  const problem = await window.podlist
    .connect(input.value.trim())
    .catch(() => "Could not open the local Library. Try again.")
  if (problem) {
    error.textContent = problem
    button.disabled = false
    cancel.disabled = false
    standalone.disabled = false
    input.readOnly = false
    button.textContent = "Check and Connect"
    input.focus()
  }
})

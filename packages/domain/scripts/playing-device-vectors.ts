/**
 * What one Device does about the Playing Device (docs/design/playing-across-devices.md).
 *
 * This Device is "phone". Each step gives the shared rules an `event` of the app or `news` of
 * the live connection, and lists every effect and request that must come of it. A step with
 * `view` also says what the playback bar shows then; only the keys it has are compared.
 * Requests are numbered with everything else that has an id, in order.
 */
type Json = { readonly [key: string]: unknown }

interface Step {
  readonly at: number
  readonly event?: Json
  readonly news?: Json
  readonly effects: ReadonlyArray<Json>
  readonly requests: ReadonlyArray<Json>
  readonly view?: Json
}
type Expected = Partial<Pick<Step, "effects" | "requests" | "view">>

const item = (episodeId = "e", position = 100, more: Json = {}) => ({
  episodeId,
  playlistId: "default",
  position,
  duration: 3600,
  speed: 1,
  sleep: null,
  ...more
})
const mac = (more: Json = {}) => ({
  id: "mac",
  name: "Mac",
  kind: "desktop",
  here: false,
  takeover: 7,
  state: "playing",
  reachable: true,
  item: item(),
  itemAgoMillis: 0,
  heardAgoMillis: 0,
  problem: null,
  handled: [],
  ...more
})
const here = (more: Json = {}) =>
  mac({ id: "phone", name: "iPhone", kind: "web", here: true, ...more })
const status = (revision: number, device: Json | null, more: Json = {}) => ({
  revision,
  device,
  offer: null,
  recent: null,
  commands: 0,
  ...more
})

const event = (at: number, event: Json, expected: Expected = {}): Step => ({
  at,
  event,
  effects: [],
  requests: [],
  ...expected
})
const news = (at: number, news: Json, expected: Expected = {}): Step => ({
  at,
  news,
  effects: [],
  requests: [],
  ...expected
})
const received = (at: number, value: Json, expected?: Expected) =>
  news(at, { _tag: "Received", status: value }, expected)
const answered = (at: number, id: number, answer: Json, expected?: Expected) =>
  news(at, { _tag: "Answered", id, answer }, expected)
const failed = (at: number, id: number, expected?: Expected) =>
  news(at, { _tag: "Failed", id, unavailable: false }, expected)
const press = (at: number, button: Json, expected?: Expected, more: Json = {}) =>
  event(at, { _tag: "Press", button, canAsk: true, exact: false, ...more }, expected)
const choose = (at: number, choice: string, expected?: Expected) =>
  event(at, { _tag: "Choose", choice }, expected)
const player = (at: number, value: Json | null, playing: boolean, expected?: Expected) =>
  event(at, { _tag: "Player", item: value, playing }, expected)
const tick = (at: number, expected?: Expected) => event(at, { _tag: "Tick" }, expected)

const play = { _tag: "Play" }
const pause = { _tag: "Pause" }
const pick = (value: Json) => ({ _tag: "PlayEntry", item: value })
const start = (value: Json, picked = false) => ({ _tag: "Start", item: value, picked })
const tell = (_tag: string, more: Json = { name: "Mac" }) => ({
  _tag: "Tell",
  message: { _tag, ...more }
})
const request = (id: number, _tag: string, more: Json = {}) => ({ id, action: { _tag, ...more } })
const take = (id: number, value: Json, continues: boolean, playing = true) =>
  request(id, "Take", { item: value, playing, continues })
const announce = (id: number, more: Json) =>
  request(id, "Announce", {
    takeover: null,
    item: null,
    playing: true,
    pressedAgoMillis: 0,
    // Without a takeover the server hasn't heard of any press.
    pressedSince: more["takeover"] == null,
    problem: null,
    handled: [],
    ...more
  })

const connected = (value: Json, expected?: Expected): ReadonlyArray<Step> => [
  news(0, { _tag: "Connected" }),
  received(0, value, expected)
]
/** This Device plays "e" from 0 and holds takeover 5. */
const playingHere: ReadonlyArray<Step> = [
  ...connected(status(1, null)),
  press(0, pick(item()), {
    effects: [start(item(), true)],
    requests: [take(1, item(), false)]
  }),
  player(100, item(), true),
  answered(200, 1, {
    _tag: "Taken",
    takeover: 5,
    item: item(),
    exact: true,
    status: status(2, here({ takeover: 5 }))
  })
]
const bar = (_tag: string, more: Json = {}) => ({ bar: { _tag, ...more } })
const other = (asOf = 0, more: Json = {}) => ({
  id: "mac",
  name: "Mac",
  kind: "desktop",
  item: item(),
  asOf,
  heardAt: asOf,
  ...more
})
const playingOn = (more: Json = {}) =>
  bar("PlayingOn", {
    device: other(),
    playing: true,
    controlling: false,
    canControl: true,
    waiting: false,
    ...more
  })

export function buildPlayingDeviceVectors() {
  const cases: Array<{ readonly name: string; readonly steps: ReadonlyArray<Step> }> = []
  const add = (name: string, ...steps: ReadonlyArray<Step>) => cases.push({ name, steps })

  add(
    "Nothing plays: Play starts at once and says so, then every 10 seconds",
    ...playingHere,
    tick(9_000),
    player(10_100, item("e", 110), true, {
      requests: [announce(2, { takeover: 5, item: item("e", 110), pressedAgoMillis: 10_100 })],
      view: { available: true, ...bar("Nothing"), moving: false }
    })
  )
  add(
    "A pause, a jump and another speed are announced at once",
    ...playingHere,
    player(5_000, item("e", 105), false, {
      requests: [
        announce(2, {
          takeover: 5,
          item: item("e", 105),
          playing: false,
          pressedAgoMillis: 5_000
        })
      ]
    }),
    // One at a time: what changes meanwhile goes with the next.
    player(5_100, item("e", 300), false),
    player(5_200, item("e", 300, { speed: 2 }), false),
    answered(
      5_300,
      2,
      { _tag: "Announced", status: status(3, here({ takeover: 5, state: "paused" })) },
      {
        requests: [
          announce(3, {
            takeover: 5,
            item: item("e", 300, { speed: 2 }),
            playing: false,
            pressedAgoMillis: 5_300
          })
        ]
      }
    )
  )
  const there = item("e", 104.5, { speed: 1.5, sleep: { _tag: "After", remainingSeconds: 60 } })
  add(
    "The same Episode plays elsewhere: ask, then move with place, speed and sleep timer",
    ...connected(status(1, mac()), { view: { available: true, ...playingOn() } }),
    press(2_000, pick(item("e", 40)), {
      view: {
        question: {
          name: "Mac",
          sameEpisode: true,
          here: item("e", 40),
          there: item()
        }
      }
    }),
    choose(3_000, "moveHere", {
      effects: [{ _tag: "Prepare", id: 1, item: item("e", 103) }],
      view: { question: null, moving: true }
    }),
    event(4_000, { _tag: "Prepared", id: 1 }, { requests: [take(2, item("e", 103), true)] }),
    received(4_100, status(2, here({ takeover: 8 }))),
    answered(
      4_500,
      2,
      { _tag: "Taken", takeover: 8, item: there, exact: true, status: status(3, here()) },
      { effects: [start(there)], view: { moving: false, ...bar("Nothing") } }
    )
  )
  add(
    "Without an answer in 3 seconds the last known place counts",
    ...connected(status(1, mac())),
    choose(2_000, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 102) }] }),
    event(3_000, { _tag: "Prepared", id: 1 }, { requests: [take(2, item("e", 102), true)] }),
    answered(
      6_000,
      2,
      { _tag: "Taken", takeover: 8, item: item(), exact: false, status: status(3, here()) },
      { effects: [start(item())] }
    )
  )
  add(
    "The Episode can't be played here: the other Device goes on",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(
      1_000,
      { _tag: "PrepareFailed", id: 1 },
      { effects: [tell("CannotPlayHere", {})], view: { moving: false, ...playingOn() } }
    )
  )
  add(
    "Getting ready takes too long, or is cancelled",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    choose(1_000, "cancel", { effects: [{ _tag: "Abandon", id: 1 }] }),
    event(1_100, { _tag: "Prepared", id: 1 }),
    choose(2_000, "moveHere", { effects: [{ _tag: "Prepare", id: 2, item: item("e", 102) }] }),
    tick(32_000, { effects: [{ _tag: "Abandon", id: 2 }, tell("CannotPlayHere", {})] })
  )
  add(
    "The other Device went on to the next Episode while this one got ready",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(1_000, { _tag: "Prepared", id: 1 }, { requests: [take(2, item(), true)] }),
    answered(
      1_300,
      2,
      { _tag: "Taken", takeover: 8, item: item("f", 1), exact: true, status: status(3, here()) },
      {
        effects: [
          { _tag: "Abandon", id: 1 },
          { _tag: "Prepare", id: 3, item: item("f", 1) }
        ]
      }
    ),
    event(2_000, { _tag: "Prepared", id: 3 }, { effects: [start(item("f", 1))] })
  )
  add(
    "Another Episode, played here: the other Device stops first",
    ...connected(status(1, mac())),
    press(1_000, pick(item("f", 0)), {
      view: {
        question: { name: "Mac", sameEpisode: false, here: item("f", 0), there: item() }
      }
    }),
    choose(2_000, "playHere", { effects: [{ _tag: "Prepare", id: 1, item: item("f", 0) }] }),
    event(3_000, { _tag: "Prepared", id: 1 }, { requests: [take(2, item("f", 0), false)] }),
    answered(
      3_400,
      2,
      { _tag: "Taken", takeover: 8, item: item("f", 0), exact: true, status: status(3, here()) },
      { effects: [start(item("f", 0), true)] }
    )
  )
  const command = (id: number, button: Json, more: Json = {}) =>
    request(id, "Command", { takeover: 7, episodeId: "e", id: `tab-${id}`, button, ...more })
  add(
    "Another Episode, played over there",
    ...connected(status(1, mac())),
    press(1_000, pick(item("f", 0))),
    choose(2_000, "playThere", {
      requests: [command(1, pick(item("f", 0)))],
      view: playingOn({ controlling: true, waiting: true })
    }),
    answered(2_100, 1, { _tag: "Accepted", status: status(2, mac()) }),
    received(2_500, status(3, mac({ item: item("f", 0), handled: ["tab-1"] })), {
      view: playingOn({ device: other(2_500, { item: item("f", 0) }), controlling: true })
    })
  )
  add(
    "Headphones can't show a question, so playback moves here",
    ...connected(status(1, mac())),
    player(500, item("e", 40), false),
    press(
      1_000,
      play,
      { effects: [{ _tag: "Prepare", id: 1, item: item("e", 101) }] },
      { canAsk: false }
    )
  )
  add(
    "While controlling, every button works the other Device, headphones too",
    ...connected(status(1, mac())),
    player(500, item("x", 40), false),
    choose(1_000, "control", { view: playingOn({ controlling: true }) }),
    press(2_000, pause, { requests: [command(1, pause)] }, { canAsk: false }),
    received(2_300, status(2, mac({ state: "paused", handled: ["tab-1"] })), {
      view: playingOn({ device: other(2_300), playing: false, controlling: true })
    }),
    press(3_000, play, { requests: [command(2, play)] }),
    // It went on to the next Episode: the controls follow.
    received(3_300, status(3, mac({ item: item("f", 0), handled: ["tab-1", "tab-2"] }))),
    press(
      4_000,
      { _tag: "Skip", seconds: 30 },
      {
        requests: [command(3, { _tag: "Skip", seconds: 30 }, { episodeId: "f" })]
      }
    ),
    answered(
      4_100,
      3,
      { _tag: "Refused", reason: "episode", status: status(4, mac({ item: item("g", 0) })) },
      { effects: [tell("Changed")] }
    ),
    choose(5_000, "releaseControl"),
    press(
      6_000,
      { _tag: "Skip", seconds: 30 },
      {
        effects: [{ _tag: "Do", button: { _tag: "Skip", seconds: 30 } }]
      }
    )
  )
  add(
    "A command that nobody carries out, and a browser that wants a click",
    ...connected(status(1, mac({ state: "paused" })), {
      view: bar("RecentlyPlayed", { name: "Mac", episodeId: "e", position: 100, at: 0 })
    }),
    received(100, status(2, mac())),
    choose(200, "control"),
    press(1_000, pause, { requests: [command(1, pause)] }),
    answered(1_100, 1, { _tag: "Accepted", status: status(3, mac()) }),
    tick(7_000, { effects: [tell("NoAnswer")] }),
    received(7_500, status(4, mac({ state: "paused" }))),
    press(8_000, play, { requests: [command(2, play)] }),
    received(
      8_400,
      status(5, mac({ state: "paused", problem: "needsClick", handled: ["tab-2"] })),
      { effects: [tell("NeedsClick")] }
    ),
    press(9_000, play, { requests: [command(3, play)] }),
    failed(9_500, 3, { effects: [tell("NoAnswer")] })
  )
  add(
    "A browser that starts, and is refused sound a moment later",
    ...connected(status(1, mac({ state: "playing" }))),
    choose(200, "control"),
    press(1_000, play, { requests: [command(1, play)] }),
    received(1_200, status(2, mac({ handled: ["tab-1"] }))),
    received(
      1_300,
      status(3, mac({ state: "paused", problem: "needsClick", handled: ["tab-1"] })),
      { effects: [tell("NeedsClick")] }
    ),
    // It is said once.
    received(
      1_400,
      status(4, mac({ state: "paused", problem: "needsClick", handled: ["tab-1"] }))
    )
  )
  add(
    "A controlled phone pauses and is suspended: its controls change to Play here",
    ...connected(status(1, mac())),
    choose(100, "control"),
    received(1_000, status(2, mac({ state: "paused" }))),
    received(5_000, status(3, mac({ state: "paused", reachable: false, itemAgoMillis: 4_000 })), {
      view: bar("RecentlyPlayed", { name: "Mac", episodeId: "e", position: 100, at: 1_000 })
    }),
    press(6_000, pick(item("e", 0)), {
      effects: [start(item(), true)],
      requests: [take(1, item(), false)]
    })
  )
  add(
    "Pause before the server has answered the press: it hears of the pause too",
    ...playingHere.slice(0, 4),
    press(120, pause, { effects: [{ _tag: "Do", button: pause }] }),
    player(150, item("e", 100.05), false),
    answered(
      200,
      1,
      {
        _tag: "Taken",
        takeover: 5,
        item: item(),
        exact: true,
        status: status(2, here({ takeover: 5 }))
      },
      {
        requests: [
          announce(2, {
            takeover: 5,
            item: item("e", 100.05),
            playing: false,
            pressedAgoMillis: 200
          })
        ]
      }
    )
  )
  add(
    "Two Devices press Play together: the server takes the later one",
    ...playingHere.slice(0, 4),
    answered(
      200,
      1,
      { _tag: "Superseded", takeover: 5, status: status(3, mac()) },
      { effects: [{ _tag: "PauseAndReport" }, tell("Moved")] }
    ),
    event(
      300,
      { _tag: "Yielded", item: item("e", 100.2) },
      {
        requests: [request(2, "Yield", { takeover: 5, item: item("e", 100.2) })],
        view: playingOn({ device: other(200) })
      }
    )
  )
  add(
    "Another Device took over while this one waited: no sound here",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(500, { _tag: "Prepared", id: 1 }, { requests: [take(2, item(), true)] }),
    answered(
      600,
      2,
      { _tag: "Superseded", takeover: 8, status: status(3, mac({ takeover: 9 })) },
      { effects: [{ _tag: "Abandon", id: 1 }, tell("Moved")] }
    )
  )
  add(
    "Told to stop: pause, then say where",
    ...playingHere,
    received(8_000, status(3, mac()), {
      effects: [{ _tag: "PauseAndReport" }, tell("Moved")]
    }),
    // The player's own report of the pause says nothing new.
    player(8_100, item("e", 107.9), false),
    event(
      8_150,
      { _tag: "Yielded", item: item("e", 107.9) },
      { requests: [request(2, "Yield", { takeover: 5, item: item("e", 107.9) })] }
    ),
    answered(8_300, 2, { _tag: "Yielded", status: status(4, mac()) })
  )
  add(
    "Playback moved while this Device was paused: it lets go without a word",
    ...playingHere,
    player(1_000, item("e", 101), false, {
      requests: [
        announce(2, { takeover: 5, item: item("e", 101), playing: false, pressedAgoMillis: 1_000 })
      ]
    }),
    answered(1_100, 2, {
      _tag: "Announced",
      status: status(3, here({ takeover: 5, state: "paused" }))
    }),
    received(2_000, status(4, mac()), {
      requests: [request(3, "Yield", { takeover: 5, item: item("e", 101) })]
    })
  )
  const offline: ReadonlyArray<Step> = [
    event(0, { _tag: "OnScreen", visible: true }),
    press(1_000, pick(item()), { effects: [start(item(), true)] }),
    player(1_100, item(), true),
    news(61_100, { _tag: "Connected" })
  ]
  add(
    "Played offline and pressed last: it goes on, and the other place is offered",
    ...offline,
    received(61_100, status(1, mac({ item: item("e", 900) })), {
      requests: [announce(1, { item: item("e", 160), pressedAgoMillis: 60_100 })]
    }),
    answered(
      61_200,
      1,
      {
        _tag: "Announced",
        status: status(2, here({ takeover: 9, item: item("e", 160) }), {
          offer: { id: 2, name: "Mac", episodeId: "e", position: 900 }
        })
      },
      { view: { offer: { id: 2, name: "Mac", episodeId: "e", position: 900 } } }
    ),
    choose(65_000, "jump", {
      effects: [{ _tag: "Do", button: { _tag: "Seek", position: 900 } }],
      view: { offer: null }
    })
  )
  add(
    "Played offline, but Play was pressed later elsewhere: it stops and says why",
    ...offline,
    received(61_100, status(1, mac()), {
      requests: [announce(1, { item: item("e", 160), pressedAgoMillis: 60_100 })]
    }),
    answered(
      61_200,
      1,
      { _tag: "Announced", status: status(2, mac()) },
      { effects: [{ _tag: "PauseAndReport" }, tell("Moved")] }
    ),
    event(61_300, { _tag: "Yielded", item: item("e", 160.2) })
  )
  add(
    "Pressed again while offline: only then does the announcement count as a newer press",
    ...playingHere,
    news(5_000, { _tag: "Disconnected" }),
    player(8_000, item("e", 108), false),
    press(20_000, play, { effects: [start(item("e", 108))] }),
    player(20_100, item("e", 108), true),
    news(30_000, { _tag: "Connected" }),
    received(30_000, status(7, mac()), {
      requests: [
        announce(2, {
          takeover: 5,
          item: item("e", 117.9),
          pressedAgoMillis: 10_000,
          pressedSince: true
        })
      ]
    }),
    answered(30_100, 2, { _tag: "Announced", status: status(8, here({ takeover: 9 })) }),
    // Now the server knows of it.
    player(40_000, item("e", 127.9), true, {
      requests: [announce(3, { takeover: 9, item: item("e", 127.9), pressedAgoMillis: 20_000 })]
    })
  )
  add(
    "The server restarts: announce again, and nothing stops",
    ...playingHere,
    news(5_000, { _tag: "Disconnected" }),
    // Still known for 10 seconds.
    tick(6_000, { view: { available: true } }),
    news(7_000, { _tag: "Connected" }),
    received(7_000, status(1_000, null), {
      requests: [announce(2, { takeover: 5, item: item("e", 106.9), pressedAgoMillis: 7_000 })]
    }),
    answered(7_100, 2, { _tag: "Announced", status: status(1_001, here({ takeover: 1_001 })) }),
    player(17_100, item("e", 117), true, {
      requests: [announce(3, { takeover: 1_001, item: item("e", 117), pressedAgoMillis: 17_100 })]
    })
  )
  add(
    "The other Device is lost: continue here from its last known place",
    ...connected(status(1, mac({ state: "lost", reachable: false, itemAgoMillis: 45_000 })), {
      view: bar("Lost", { device: other(-45_000, { heardAt: 0 }) })
    }),
    choose(1_000, "continueHere", {
      effects: [start(item())],
      requests: [take(1, item(), false)]
    })
  )
  add(
    "Play while the other Device is lost asks nothing",
    ...connected(status(1, mac({ state: "lost", reachable: false }))),
    press(1_000, pick(item("e", 20)), {
      effects: [start(item(), true)],
      requests: [take(1, item(), false)]
    })
  )
  add(
    "A chosen place is kept, whatever the other Device's was",
    ...connected(status(1, mac({ state: "paused" }))),
    press(
      1_000,
      pick(item("e", 900)),
      { effects: [start(item("e", 900), true)], requests: [take(1, item("e", 900), false)] },
      { exact: true }
    )
  )
  const interrupted = (at: number): ReadonlyArray<Step> => [
    ...playingHere,
    player(1_000, item("e", 101), false, {
      requests: [
        announce(2, { takeover: 5, item: item("e", 101), playing: false, pressedAgoMillis: 1_000 })
      ]
    }),
    answered(1_100, 2, {
      _tag: "Announced",
      status: status(3, here({ takeover: 5, state: "paused" }))
    }),
    event(
      at,
      { _tag: "WantsToResume", reason: "interruption" },
      {
        requests: [
          announce(3, { takeover: 5, item: item("e", 101), playing: false, pressedAgoMillis: at })
        ]
      }
    )
  ]
  add(
    "A phone call ends and playback is still here: it goes on",
    ...interrupted(20_000),
    answered(
      20_200,
      3,
      { _tag: "Announced", status: status(4, here({ takeover: 5, state: "paused" })) },
      { effects: [start(item("e", 101))] }
    )
  )
  add(
    "A phone call ends after playback has moved: it stays paused",
    ...interrupted(20_000),
    answered(
      20_200,
      3,
      { _tag: "Announced", status: status(4, mac()) },
      { requests: [request(4, "Yield", { takeover: 5, item: item("e", 101) })] }
    ),
    tick(23_000),
    event(24_000, { _tag: "WantsToResume", reason: "interruption" })
  )
  add(
    "A phone call ends without a network: it goes on",
    ...interrupted(20_000),
    failed(21_000, 3),
    news(21_000, { _tag: "Disconnected" }),
    tick(22_999),
    tick(23_000, { effects: [start(item("e", 101))] })
  )
  add(
    "A Mac wakes and playback has moved, or it can't find out: it stays paused",
    ...playingHere,
    player(1_000, item("e", 101), false, {
      requests: [
        announce(2, { takeover: 5, item: item("e", 101), playing: false, pressedAgoMillis: 1_000 })
      ]
    }),
    failed(2_000, 2),
    news(2_000, { _tag: "Disconnected" }),
    event(9_000_000, { _tag: "WantsToResume", reason: "wake" }),
    tick(9_003_000),
    event(9_010_000, { _tag: "WantsToResume", reason: "wake" }),
    news(9_011_000, { _tag: "Connected" }),
    received(9_011_000, status(9, mac()), {
      requests: [
        announce(3, {
          takeover: 5,
          item: item("e", 101),
          playing: false,
          pressedAgoMillis: 9_011_000
        })
      ]
    }),
    answered(
      9_011_100,
      3,
      { _tag: "Announced", status: status(9, mac()) },
      { requests: [request(4, "Yield", { takeover: 5, item: item("e", 101) })] }
    ),
    tick(9_013_000)
  )
  const commanded = (at: number, ago: number, button: Json, episodeId = "e") =>
    [
      received(at, status(3, here({ takeover: 5 }), { commands: 1 }), {
        requests: [request(2, "Claim")]
      }),
      {
        answer: {
          _tag: "Commands",
          commands: [{ id: "c", episodeId, button, agoMillis: ago }],
          status: status(4, here({ takeover: 5 }))
        }
      }
    ] as const
  const [asked, fresh] = commanded(2_000, 50, pause)
  add(
    "A command from another Device is carried out and reported",
    ...playingHere,
    asked,
    answered(2_100, 2, fresh.answer, {
      effects: [{ _tag: "Do", button: pause }],
      requests: [
        announce(3, {
          takeover: 5,
          item: item("e", 102),
          pressedAgoMillis: 2_100,
          handled: ["c"]
        })
      ]
    })
  )
  const paused: ReadonlyArray<Step> = [
    ...playingHere,
    player(1_000, item("e", 101), false, {
      requests: [
        announce(2, { takeover: 5, item: item("e", 101), playing: false, pressedAgoMillis: 1_000 })
      ]
    }),
    answered(1_100, 2, {
      _tag: "Announced",
      status: status(3, here({ takeover: 5, state: "paused" }))
    }),
    received(2_000, status(4, here({ takeover: 5, state: "paused" }), { commands: 1 }), {
      requests: [request(3, "Claim")]
    })
  ]
  const commands = (agoMillis: number, episodeId = "e", takeover = 5) => ({
    _tag: "Commands",
    commands: [{ id: "c", episodeId, button: play, agoMillis }],
    status: status(5, here({ takeover, state: "paused" }))
  })
  add(
    "Play from afar starts sound here",
    ...paused,
    answered(2_100, 3, commands(100), {
      effects: [start(item("e", 101))],
      requests: [
        announce(4, {
          takeover: 5,
          item: item("e", 101),
          pressedAgoMillis: 0,
          pressedSince: true,
          handled: ["c"]
        })
      ]
    }),
    // A browser that wants a click first.
    event(2_200, { _tag: "StartFailed", needsClick: true }, {}),
    answered(
      2_300,
      4,
      { _tag: "Announced", status: status(6, here({ takeover: 5 })) },
      {
        requests: [
          announce(5, {
            takeover: 5,
            item: item("e", 101),
            playing: false,
            pressedAgoMillis: 200,
            problem: "needsClick",
            handled: ["c"]
          })
        ]
      }
    )
  )
  add(
    "A command that waited too long never starts sound",
    ...paused,
    answered(2_100, 3, commands(4_900))
  )
  add(
    "Nor one whose answer was on its way for minutes",
    ...paused,
    answered(602_000, 3, commands(0))
  )
  add(
    "Nor one that was meant for an earlier Episode",
    ...paused,
    answered(2_100, 3, commands(0, "x"))
  )
  add(
    "A takeover that is answered too late never starts sound",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(500, { _tag: "Prepared", id: 1 }, { requests: [take(2, item(), true)] }),
    answered(
      11_000,
      2,
      { _tag: "Taken", takeover: 8, item: item(), exact: true, status: status(3, here()) },
      {
        effects: [{ _tag: "Abandon", id: 1 }],
        requests: [
          announce(3, { takeover: 7, item: item(), playing: false, pressedAgoMillis: 10_500 })
        ]
      }
    )
  )
  add(
    "The server goes away during a move: it plays here, as when offline",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(500, { _tag: "Prepared", id: 1 }, { requests: [take(2, item(), true)] }),
    failed(3_000, 2, { effects: [start(item())] }),
    news(3_000, { _tag: "Disconnected" })
  )
  add(
    "Offline, Play plays here at once and the bar shows nothing",
    ...connected(status(1, mac())),
    news(1_000, { _tag: "Disconnected" }),
    tick(11_000, { view: { available: false, ...bar("Nothing") } }),
    press(12_000, pick(item("e", 5)), { effects: [start(item("e", 5), true)] })
  )
  add(
    "Several tabs of one browser are one Device: no question between them",
    ...connected(status(1, mac({ id: "phone", name: "iPhone" })), { view: bar("Nothing") }),
    press(1_000, pick(item("e", 5)), {
      effects: [{ _tag: "Prepare", id: 1, item: item("e", 101) }]
    })
  )
  add(
    "The app was killed while it played: after a restart Play starts at once, from its own place",
    ...connected(status(1, mac({ id: "phone", name: "iPhone", reachable: false })), {
      view: bar("Nothing")
    }),
    player(500, item("e", 95), false),
    press(1_000, play, {
      effects: [start(item("e", 95))],
      requests: [take(1, item("e", 95), false)]
    })
  )
  add(
    "An older server, or none: everything is as before",
    news(0, { _tag: "Connected" }),
    press(1_000, pick(item()), { effects: [start(item(), true)] }),
    player(1_100, item(), true, { view: { available: false, ...bar("Nothing") } }),
    player(5_000, item("e", 104), false),
    event(6_000, { _tag: "WantsToResume", reason: "wake" }, { effects: [start(item("e", 104))] }),
    event(
      7_000,
      { _tag: "WantsToRewind", playlistId: "default" },
      { effects: [{ _tag: "Rewind" }] }
    )
  )
  add(
    "An older app is only shown as recent",
    ...connected(
      status(1, null, {
        recent: {
          id: "tablet",
          name: "Tablet",
          kind: "android",
          episodeId: "e",
          playlistId: "default",
          position: 50,
          agoMillis: 120_000
        }
      }),
      {
        view: bar("RecentlyPlayed", {
          name: "Tablet",
          episodeId: "e",
          position: 50,
          at: -120_000
        })
      }
    ),
    press(1_000, pick(item()), {
      effects: [start(item(), true)],
      requests: [take(1, item(), false)]
    })
  )
  add(
    "The Playing Device was removed from the server",
    ...connected(status(1, mac())),
    choose(100, "control"),
    received(1_000, status(2, null), { view: bar("Nothing") })
  )
  add(
    "Rewind while another Device plays that Playlist: it pauses first",
    ...connected(status(1, mac())),
    event(500, { _tag: "WantsToRewind", playlistId: "other" }, { effects: [{ _tag: "Rewind" }] }),
    event(
      1_000,
      { _tag: "WantsToRewind", playlistId: "default" },
      { requests: [take(1, item("e", 101), true, false)] }
    ),
    answered(
      1_400,
      1,
      {
        _tag: "Taken",
        takeover: 8,
        item: item("e", 101.2),
        exact: true,
        status: status(3, here({ takeover: 8, state: "paused" }))
      },
      {
        effects: [{ _tag: "Rewind" }],
        requests: [announce(2, { takeover: 8, playing: false, pressedAgoMillis: 86_400_000 })]
      }
    )
  )
  return { device: { deviceId: "phone", instance: "tab" }, cases }
}

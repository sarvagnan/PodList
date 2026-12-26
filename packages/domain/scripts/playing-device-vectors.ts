/**
 * What one Device does about the Playing Device (docs/design/playing-across-devices.md).
 *
 * This Device is "phone". Each step gives the shared rules an `event` of the app or `news` of
 * the live connection, and lists every effect and request that must come of it. A step with
 * `view` also says what the playback bar shows then; only the keys it has are compared.
 * Requests are numbered with everything else that has an id, in order. The server's clock is
 * 1,000,000 ms ahead of `at`, and nothing takes any time on its way unless a case says so.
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
/** The press of Play that took playback there, a number of its own. */
const pressOf = (takeover: number) => takeover + 100
const mac = (more: Json & { readonly takeover?: number } = {}) => ({
  id: "mac",
  name: "Mac",
  kind: "desktop",
  here: false,
  takeover: 7,
  press: pressOf(more.takeover ?? 7),
  state: "playing",
  reachable: true,
  item: item(),
  itemAgoMillis: 0,
  heardAgoMillis: 0,
  problem: null,
  handled: [],
  ...more
})
const here = (more: Json & { readonly takeover?: number } = {}) =>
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
const clock = (at: number) => 1_000_000 + at
const received = (at: number, value: Json, expected?: Expected) =>
  news(at, { _tag: "Received", status: { clock: clock(at), ...value } }, expected)
const answered = (
  at: number,
  id: number,
  answer: Json & { readonly status: Json },
  expected?: Expected
) =>
  news(
    at,
    {
      _tag: "Answered",
      id,
      answer: { ...answer, status: { clock: clock(at), ...answer.status } }
    },
    expected
  )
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
const rewind = (playlistId = "default") => ({ _tag: "Rewind", playlistId })
const tell = (_tag: string, more: Json = { name: "Mac" }) => ({
  _tag: "Tell",
  message: { _tag, ...more }
})
const request = (id: number, _tag: string, more: Json = {}) => ({ id, action: { _tag, ...more } })
interface Take {
  readonly continues?: boolean
  readonly playing?: boolean
  /** The takeover that was seen, with the press it goes by. */
  readonly from?: number
  readonly pressed: number
  /** When that was later, after the audio got ready. */
  readonly asked?: number
}
const take = (
  id: number,
  value: Json,
  { continues = false, playing = true, from, pressed, asked = pressed }: Take
) =>
  request(id, "Take", {
    item: value,
    playing,
    continues,
    from: from === undefined ? null : pressOf(from),
    pressedAt: clock(pressed),
    askedAt: clock(asked)
  })
const announce = (id: number, more: Json) =>
  request(id, "Announce", {
    takeover: null,
    item: null,
    playing: true,
    pressedAt: clock(0),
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
    requests: [take(1, item(), { pressed: 0 })]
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
      requests: [announce(2, { takeover: 5, item: item("e", 110) })],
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
          playing: false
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
            playing: false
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
    event(
      4_000,
      { _tag: "Prepared", id: 1 },
      {
        requests: [take(2, item(), { continues: true, from: 7, pressed: 3_000, asked: 4_000 })]
      }
    ),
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
    event(
      3_000,
      { _tag: "Prepared", id: 1 },
      {
        requests: [take(2, item(), { continues: true, from: 7, pressed: 2_000, asked: 3_000 })]
      }
    ),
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
    event(
      1_000,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 1_000 })] }
    ),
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
    event(
      3_000,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item("f", 0), { from: 7, pressed: 2_000, asked: 3_000 })] }
    ),
    answered(
      3_400,
      2,
      { _tag: "Taken", takeover: 8, item: item("f", 0), exact: true, status: status(3, here()) },
      { effects: [start(item("f", 0), true)] }
    )
  )
  const command = (at: number, id: number, button: Json, more: Json = {}) =>
    request(id, "Command", {
      takeover: 7,
      episodeId: "e",
      id: `tab-${id}`,
      pressedAt: clock(at),
      button,
      ...more
    })
  add(
    "Another Episode, played over there",
    ...connected(status(1, mac())),
    press(1_000, pick(item("f", 0))),
    choose(2_000, "playThere", {
      requests: [command(2_000, 1, pick(item("f", 0)))],
      view: playingOn({ controlling: true, waiting: true })
    }),
    answered(2_100, 1, { _tag: "Accepted", status: status(2, mac()) }),
    received(2_500, status(3, mac({ item: item("f", 0), handled: ["tab-1"] })), {
      view: playingOn({ device: other(2_500, { item: item("f", 0) }), controlling: true })
    })
  )
  add(
    "The other Device got to that Episode by itself while the question stood",
    ...connected(status(1, mac())),
    press(1_000, pick(item("f", 0))),
    received(9_000, status(2, mac({ state: "paused", item: item("f", 30) }))),
    choose(10_000, "playThere", {
      requests: [command(10_000, 1, play, { episodeId: "f" })]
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
    press(2_000, pause, { requests: [command(2_000, 1, pause)] }, { canAsk: false }),
    received(2_300, status(2, mac({ state: "paused", handled: ["tab-1"] })), {
      view: playingOn({ device: other(2_300), playing: false, controlling: true })
    }),
    press(3_000, play, { requests: [command(3_000, 2, play)] }),
    // It went on to the next Episode: the controls follow.
    received(3_300, status(3, mac({ item: item("f", 0), handled: ["tab-1", "tab-2"] }))),
    press(
      4_000,
      { _tag: "Skip", seconds: 30 },
      {
        requests: [command(4_000, 3, { _tag: "Skip", seconds: 30 }, { episodeId: "f" })]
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
    press(1_000, pause, { requests: [command(1_000, 1, pause)] }),
    answered(1_100, 1, { _tag: "Accepted", status: status(3, mac()) }),
    tick(7_000, { effects: [tell("NoAnswer")] }),
    received(7_500, status(4, mac({ state: "paused" }))),
    press(8_000, play, { requests: [command(8_000, 2, play)] }),
    received(8_400, status(5, mac({ handled: ["tab-2"] })), {
      view: { bar: playingOn({ device: other(8_400), controlling: true }).bar }
    }),
    // play() was refused there a moment later.
    received(
      8_450,
      status(6, mac({ state: "paused", problem: "needsClick", handled: ["tab-2"] })),
      { effects: [tell("NeedsClick")] }
    ),
    // Another word from it says nothing new.
    received(9_000, status(7, mac({ state: "paused", problem: "needsClick", handled: ["tab-2"] }))),
    press(12_000, play, { requests: [command(12_000, 3, play)] }),
    failed(12_500, 3, { effects: [tell("NoAnswer")] })
  )
  add(
    "A browser that starts, and is refused sound a moment later",
    ...connected(status(1, mac({ state: "playing" }))),
    choose(200, "control"),
    press(1_000, play, { requests: [command(1_000, 1, play)] }),
    received(1_200, status(2, mac({ handled: ["tab-1"] }))),
    received(
      1_300,
      status(3, mac({ state: "paused", problem: "needsClick", handled: ["tab-1"] })),
      { effects: [tell("NeedsClick")] }
    ),
    // It is said once.
    received(1_400, status(4, mac({ state: "paused", problem: "needsClick", handled: ["tab-1"] })))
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
      requests: [take(1, item(), { pressed: 6_000 })]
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
            playing: false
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
    event(
      500,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 500 })] }
    ),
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
      requests: [announce(2, { takeover: 5, item: item("e", 101), playing: false })]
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
      requests: [announce(1, { item: item("e", 160), pressedAt: clock(1_000) })]
    }),
    answered(
      61_200,
      1,
      {
        _tag: "Announced",
        status: status(2, here({ takeover: 9, item: item("e", 160) }), {
          offer: { id: 2, name: "Mac", episodeId: "e", playlistId: "default", position: 900 }
        })
      },
      {
        view: {
          offer: { id: 2, name: "Mac", episodeId: "e", playlistId: "default", position: 900 }
        }
      }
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
      requests: [announce(1, { item: item("e", 160), pressedAt: clock(1_000) })]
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
          pressedAt: clock(20_000),
          pressedSince: true
        })
      ]
    }),
    answered(30_100, 2, { _tag: "Announced", status: status(8, here({ takeover: 9 })) }),
    // Now the server knows of it.
    player(40_000, item("e", 127.9), true, {
      requests: [announce(3, { takeover: 9, item: item("e", 127.9), pressedAt: clock(20_000) })]
    })
  )
  for (const [name, answer, effects] of [
    ["the later press goes on", here({ takeover: 8, item: item("f", 0) }), []],
    ["the earlier press stops", mac({ takeover: 7 }), [{ _tag: "PauseAndReport" }, tell("Moved")]]
  ] as const)
    add(
      `Play here just as playback moves away: ${name}`,
      ...playingHere,
      press(2_000, pick(item("f", 0)), { effects: [start(item("f", 0), true)] }),
      // The server hasn't heard of the press, so nothing stops yet.
      received(2_050, status(3, mac({ takeover: 7 })), {
        requests: [
          announce(2, {
            takeover: 5,
            item: item("f", 0.05),
            pressedAt: clock(2_000),
            pressedSince: true
          })
        ]
      }),
      answered(2_150, 2, { _tag: "Announced", status: status(4, answer) }, { effects })
    )
  add(
    "The server restarts: announce again, and nothing stops",
    ...playingHere,
    news(5_000, { _tag: "Disconnected" }),
    // Still known for 10 seconds.
    tick(6_000, { view: { available: true } }),
    news(7_000, { _tag: "Connected" }),
    received(7_000, status(1_000, null), {
      requests: [announce(2, { takeover: 5, item: item("e", 106.9) })]
    }),
    answered(7_100, 2, { _tag: "Announced", status: status(1_001, here({ takeover: 1_001 })) }),
    player(17_100, item("e", 117), true, {
      requests: [announce(3, { takeover: 1_001, item: item("e", 117) })]
    })
  )
  add(
    "The other Device is lost: continue here from its last known place",
    ...connected(status(1, mac({ state: "lost", reachable: false, itemAgoMillis: 45_000 })), {
      view: bar("Lost", { device: other(-45_000, { heardAt: 0 }) })
    }),
    choose(1_000, "continueHere", {
      effects: [start(item())],
      requests: [take(1, item(), { pressed: 1_000 })]
    })
  )
  add(
    "Play while the other Device is lost asks nothing",
    ...connected(status(1, mac({ state: "lost", reachable: false }))),
    press(1_000, pick(item("e", 20)), {
      effects: [start(item(), true)],
      requests: [take(1, item(), { pressed: 1_000 })]
    })
  )
  add(
    "A chosen place is kept, whatever the other Device's was",
    ...connected(status(1, mac({ state: "paused" }))),
    press(
      1_000,
      pick(item("e", 900)),
      {
        effects: [start(item("e", 900), true)],
        requests: [take(1, item("e", 900), { pressed: 1_000 })]
      },
      { exact: true }
    )
  )
  const interrupted = (at: number): ReadonlyArray<Step> => [
    ...playingHere,
    player(1_000, item("e", 101), false, {
      requests: [announce(2, { takeover: 5, item: item("e", 101), playing: false })]
    }),
    answered(1_100, 2, {
      _tag: "Announced",
      status: status(3, here({ takeover: 5, state: "paused" }))
    }),
    event(
      at,
      { _tag: "WantsToResume", reason: "interruption" },
      {
        requests: [announce(3, { takeover: 5, item: item("e", 101), playing: false })]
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
      requests: [announce(2, { takeover: 5, item: item("e", 101), playing: false })]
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
          playing: false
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
        // The player takes a moment to stop, but the other Device already shows it as paused.
        announce(3, { takeover: 5, item: item("e", 102), playing: false, handled: ["c"] })
      ]
    }),
    // It says again that it plays, and then where it stopped.
    player(2_120, item("e", 102), true, { requests: [] }),
    player(2_150, item("e", 102.1), false, { requests: [] }),
    answered(
      2_200,
      3,
      { _tag: "Announced", status: status(5, here({ takeover: 5, state: "paused" })) },
      {
        requests: [
          announce(4, { takeover: 5, item: item("e", 102.1), playing: false, handled: ["c"] })
        ]
      }
    )
  )
  const pickedFromAfar = (sleep: Json, brought: Json | null, then: Json | null) => {
    const loaded = item("e", 100, { sleep })
    const paused = here({ takeover: 5, state: "paused", item: loaded })
    const button = pick(item("f", 50, { sleep: brought }))
    return [
      player(0, loaded, false),
      ...connected(status(2, paused), {
        requests: [
          announce(1, { item: loaded, playing: false, pressedAt: null, pressedSince: false })
        ]
      }),
      answered(0, 1, { _tag: "Announced", status: status(2, paused) }),
      received(2_000, status(3, paused, { commands: 1 }), { requests: [request(2, "Claim")] }),
      answered(
        2_000,
        2,
        {
          _tag: "Commands",
          commands: [{ id: "c", episodeId: "e", button, agoMillis: 0 }],
          status: status(4, paused)
        },
        {
          effects: [start(item("f", 50, { sleep: then }), true)],
          requests: [
            announce(3, {
              takeover: 5,
              item: item("f", 50, { sleep: then }),
              pressedAt: clock(2_000),
              pressedSince: true,
              handled: ["c"]
            })
          ]
        }
      )
    ]
  }
  const timer = (remainingSeconds: number) => ({ _tag: "After", remainingSeconds })
  add(
    "Another Episode is picked from afar: a timer that runs here goes on",
    ...pickedFromAfar(timer(600), null, timer(600))
  )
  add(
    "Another Episode is picked from afar with a timer: that one counts",
    ...pickedFromAfar(timer(600), timer(60), timer(60))
  )
  add(
    "Another Episode is picked from afar: the end of the Chapter was about the one before",
    ...pickedFromAfar({ _tag: "ChapterEnd" }, null, null)
  )
  add(
    "A player that plays on after a Pause from afar is reported as playing",
    ...playingHere,
    asked,
    answered(2_100, 2, fresh.answer, {
      effects: [{ _tag: "Do", button: pause }],
      requests: [announce(3, { takeover: 5, item: item("e", 102), playing: false, handled: ["c"] })]
    }),
    answered(2_200, 3, {
      _tag: "Announced",
      status: status(5, here({ takeover: 5, state: "paused" }))
    }),
    tick(3_100, {
      requests: [announce(4, { takeover: 5, item: item("e", 103), handled: ["c"] })]
    })
  )
  add(
    "Pause and Play from afar at once: it goes on where it is",
    ...playingHere,
    asked,
    answered(
      2_100,
      2,
      {
        _tag: "Commands",
        commands: [
          { id: "c", episodeId: "e", button: pause, agoMillis: 60 },
          { id: "d", episodeId: "e", button: play, agoMillis: 0 }
        ],
        status: status(4, here({ takeover: 5 }))
      },
      {
        effects: [{ _tag: "Do", button: pause }, start(item("e", 102))],
        requests: [
          announce(3, {
            takeover: 5,
            item: item("e", 102),
            // When it was pressed there, not when it was fetched.
            pressedAt: clock(2_000),
            pressedSince: true,
            handled: ["c", "d"]
          })
        ]
      }
    )
  )
  const paused: ReadonlyArray<Step> = [
    ...playingHere,
    player(1_000, item("e", 101), false, {
      requests: [announce(2, { takeover: 5, item: item("e", 101), playing: false })]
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
          pressedAt: clock(1_900),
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
            pressedAt: clock(1_900),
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
    event(
      500,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 500 })] }
    ),
    tick(5_500, {
      effects: [{ _tag: "Abandon", id: 1 }, tell("NoAnswer")],
      view: { moving: false }
    }),
    // Playback is here then, paused. Nothing is loaded.
    answered(
      6_000,
      2,
      { _tag: "Taken", takeover: 8, item: item(), exact: true, status: status(3, here()) },
      {
        requests: [
          announce(3, { takeover: 7, playing: false, pressedAt: null, pressedSince: false })
        ]
      }
    )
  )
  add(
    "The server goes away during a move: it plays here, as when offline",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(
      500,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 500 })] }
    ),
    failed(3_000, 2, { effects: [start(item())] }),
    news(3_000, { _tag: "Disconnected" })
  )
  add(
    "A Rewind elsewhere reaches the Episode loaded here while its move waits: that place counts",
    ...connected(status(1, mac())),
    player(100, item("f", 300), false),
    press(1_000, play),
    player(1_500, item("f", 200), false),
    choose(2_000, "playHere", { effects: [{ _tag: "Prepare", id: 1, item: item("f", 200) }] }),
    event(
      2_100,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item("f", 200), { from: 7, pressed: 2_000, asked: 2_100 })] }
    ),
    player(2_200, item("f", 0), false),
    answered(
      2_300,
      2,
      {
        _tag: "Taken",
        takeover: 8,
        item: item("f", 200),
        exact: true,
        status: status(2, here({ takeover: 8, item: item("f", 200) }))
      },
      { effects: [start(item("f", 0))] }
    )
  )
  add(
    "Nothing plays there any more when a move is ready, and the Library was rewound: that counts",
    ...connected(status(1, mac())),
    player(100, item("e", 90), false),
    choose(1_000, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 101) }] }),
    received(1_100, status(2, null)),
    player(1_200, item("e", 0), false),
    event(
      1_500,
      { _tag: "Prepared", id: 1 },
      {
        requests: [
          take(2, item("e", 0), { continues: true, from: 7, pressed: 1_000, asked: 1_500 })
        ]
      }
    )
  )
  add(
    "The Episode that plays here is picked: it goes on, whatever the Library says by then",
    ...playingHere,
    press(5_000, pick(item("e", 0)), { effects: [start(item("e", 104.9), true)] })
  )
  add(
    "The server forgot who plays during a move: it goes on where that was last heard, not guessed",
    ...connected(status(1, mac())),
    choose(20_000, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 120) }] }),
    received(20_100, status(2, null)),
    event(
      20_500,
      { _tag: "Prepared", id: 1 },
      {
        requests: [take(2, item(), { continues: true, from: 7, pressed: 20_000, asked: 20_500 })]
      }
    ),
    answered(
      20_600,
      2,
      {
        _tag: "Taken",
        takeover: 8,
        item: item(),
        exact: true,
        status: status(3, here({ takeover: 8 }))
      },
      { effects: [start(item())] }
    )
  )
  add(
    "The connection breaks during a move: it goes on where the other Device was last heard",
    ...connected(status(1, mac())),
    choose(20_000, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 120) }] }),
    news(20_100, { _tag: "Disconnected" }),
    event(20_500, { _tag: "Prepared", id: 1 }, { effects: [start(item())] })
  )
  add(
    "Offline, Play plays here at once and the bar shows nothing",
    ...connected(status(1, mac())),
    news(1_000, { _tag: "Disconnected" }),
    tick(11_000, { view: { available: false, ...bar("Nothing") } }),
    press(12_000, pick(item("f", 5)), { effects: [start(item("f", 5), true)] })
  )
  add(
    "Several tabs of one browser are one Device: no question between them",
    ...connected(status(1, mac({ id: "phone", name: "iPhone" })), { view: bar("Nothing") }),
    press(1_000, pick(item("e", 5)), {
      effects: [{ _tag: "Prepare", id: 1, item: item("e", 101) }]
    })
  )
  add(
    "The app was killed while it played: after a restart Play starts at once, at the newest place",
    ...connected(status(1, mac({ id: "phone", name: "iPhone", reachable: false })), {
      view: bar("Nothing")
    }),
    player(500, item("e", 95), false),
    press(1_000, play, {
      effects: [start(item("e", 100))],
      requests: [take(1, item("e", 100), { pressed: 1_000 })]
    })
  )
  add(
    "The app was killed, and what it has stored is from after what the server heard",
    ...connected(status(1, mac({ id: "phone", name: "iPhone", reachable: false }))),
    player(500, item("e", 1_600), false),
    press(1_000, play, {
      effects: [start(item("e", 1_600))],
      requests: [take(1, item("e", 1_600), { pressed: 1_000 })]
    })
  )
  add(
    "An older server, or none: everything is as before",
    news(0, { _tag: "Connected" }),
    press(1_000, pick(item()), { effects: [start(item(), true)] }),
    player(1_100, item(), true, { view: { available: false, ...bar("Nothing") } }),
    player(5_000, item("e", 104), false),
    event(6_000, { _tag: "WantsToResume", reason: "wake" }, { effects: [start(item("e", 104))] }),
    event(7_000, { _tag: "WantsToRewind", playlistId: "default" }, { effects: [rewind()] })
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
      requests: [take(1, item(), { pressed: 1_000 })]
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
    event(500, { _tag: "WantsToRewind", playlistId: "other" }, { effects: [rewind("other")] }),
    event(
      1_000,
      { _tag: "WantsToRewind", playlistId: "default" },
      {
        requests: [
          take(1, item("e", 101), { continues: true, playing: false, from: 7, pressed: 1_000 })
        ]
      }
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
        effects: [rewind()],
        requests: [announce(2, { takeover: 8, playing: false, pressedAt: null })]
      }
    )
  )

  add(
    "Play while a Rewind waits does nothing, and what the Rewind leaves here is said after it",
    ...connected(status(1, mac())),
    player(100, item("e", 90), false),
    event(
      1_000,
      { _tag: "WantsToRewind", playlistId: "default" },
      {
        requests: [
          take(1, item("e", 101), { continues: true, playing: false, from: 7, pressed: 1_000 })
        ]
      }
    ),
    press(1_100, play),
    press(1_200, pick(item("f", 50))),
    choose(1_300, "moveHere"),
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
      { effects: [rewind()] }
    ),
    player(1_500, item("e", 0), false, {
      requests: [announce(2, { takeover: 8, item: item("e", 0), playing: false, pressedAt: null })]
    }),
    press(2_000, play, { effects: [start(item("e", 0))] })
  )
  add(
    "During a move a jump does nothing, and a Rewind of that Playlist ends the move",
    ...connected(status(1, mac())),
    player(100, item("e", 90), false),
    choose(1_000, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 101) }] }),
    press(1_100, { _tag: "Skip", seconds: 30 }),
    event(
      1_200,
      { _tag: "WantsToRewind", playlistId: "default" },
      {
        effects: [{ _tag: "Abandon", id: 1 }],
        requests: [
          take(2, item("e", 101.2), { continues: true, playing: false, from: 7, pressed: 1_200 })
        ]
      }
    )
  )

  const loaded = (at: number, value: Json) => player(at, value, false)
  const pausedThere = (more: Json = {}) => mac({ state: "paused", item: item("e", 500), ...more })
  add(
    "A place that was chosen here since is newer than the one of a Device that stopped",
    ...connected(status(1, pausedThere())),
    loaded(100, item("e", 480)),
    // Paused a moment ago: the Library here hasn't heard yet.
    press(
      10_000,
      { _tag: "Seek", position: 2_000 },
      { effects: [{ _tag: "Do", button: { _tag: "Seek", position: 2_000 } }] }
    ),
    press(11_000, play, {
      effects: [start(item("e", 2_000))],
      requests: [take(1, item("e", 2_000), { pressed: 11_000 })]
    })
  )
  add(
    "A Rewind here is newer too",
    ...connected(status(1, pausedThere())),
    event(1_000, { _tag: "WantsToRewind", playlistId: "default" }, { effects: [rewind()] }),
    press(2_000, pick(item("e", 0)), {
      effects: [start(item("e", 0), true)],
      requests: [take(1, item("e", 0), { pressed: 2_000 })]
    })
  )
  add(
    "The last known place of a lost Device is old by now, and the Library has a newer one",
    ...connected(status(1, mac({ state: "lost", reachable: false, itemAgoMillis: 1_500_000 })), {}),
    press(1_000, pick(item("e", 1_600)), {
      effects: [start(item("e", 1_600), true)],
      requests: [take(1, item("e", 1_600), { pressed: 1_000 })]
    })
  )
  add(
    "Without a connection the last place heard of still counts",
    ...connected(status(1, mac({ state: "paused", item: item("e", 1_600) }))),
    news(1_000, { _tag: "Disconnected" }),
    press(30_000, pick(item("e", 100)), { effects: [start(item("e", 1_600), true)] })
  )
  add(
    "It was saved a little earlier than the server heard: the later place counts at any age",
    ...connected(status(1, mac({ state: "lost", reachable: false, itemAgoMillis: 1_500_000 })), {}),
    press(1_000, pick(item("e", 90)), {
      effects: [start(item(), true)],
      requests: [take(1, item(), { pressed: 1_000 })]
    })
  )
  add(
    "Continue here offers the newer place, when that is here",
    ...connected(status(1, mac({ state: "lost", reachable: false, itemAgoMillis: 60_000 }))),
    loaded(100, item("e", 95)),
    press(
      1_000,
      { _tag: "Seek", position: 700 },
      {
        effects: [{ _tag: "Do", button: { _tag: "Seek", position: 700 } }],
        view: bar("Lost", { device: other(1_000, { item: item("e", 700), heardAt: 0 }) })
      }
    ),
    choose(2_000, "continueHere", {
      effects: [start(item("e", 700))],
      requests: [take(1, item("e", 700), { pressed: 2_000 })]
    })
  )
  add(
    "Another run of this app knew less than its Library",
    ...connected(status(1, mac({ id: "phone", name: "iPhone", state: "lost", reachable: false }))),
    loaded(100, item("e", 900)),
    press(1_000, play, {
      effects: [start(item("e", 900))],
      requests: [take(1, item("e", 900), { pressed: 1_000 })]
    })
  )
  add(
    "A press has the time of the server's clock, never later than it was",
    news(0, { _tag: "Connected" }),
    // This took 700 ms to get here, the next one only 100 ms.
    received(700, { ...status(1, mac()), clock: clock(0) }),
    received(5_100, { ...status(1, mac()), clock: clock(5_000) }),
    received(9_000, { ...status(1, mac()), clock: clock(8_200) }),
    choose(9_500, "control"),
    press(10_000, pause, {
      requests: [
        request(1, "Command", {
          takeover: 7,
          episodeId: "e",
          id: "tab-1",
          pressedAt: clock(9_900),
          button: pause
        })
      ]
    })
  )
  add(
    "A takeover that got there too late: what plays here is announced instead",
    ...playingHere.slice(0, 4),
    answered(
      6_000,
      1,
      { _tag: "Refused", reason: "late", status: status(3, mac()) },
      { requests: [announce(2, { item: item("e", 105.9), pressedSince: true })] }
    )
  )
  add(
    "Play, then Pause before the server answered",
    ...connected(status(1, null)),
    press(0, pick(item()), {
      effects: [start(item(), true)],
      requests: [take(1, item(), { pressed: 0 })]
    }),
    player(100, item(), true),
    press(300, pause, { effects: [{ _tag: "Do", button: pause }] }),
    player(350, item("e", 100.2), false),
    answered(
      600,
      1,
      {
        _tag: "Taken",
        takeover: 5,
        item: item(),
        exact: true,
        status: status(2, here({ takeover: 5 }))
      },
      { requests: [announce(2, { takeover: 5, item: item("e", 100.2), playing: false })] }
    )
  )
  add(
    "Play, then Pause, and the answer is lost: the server may think it plays",
    ...connected(status(1, null)),
    press(0, pick(item()), {
      effects: [start(item(), true)],
      requests: [take(1, item(), { pressed: 0 })]
    }),
    player(100, item(), true),
    player(350, item("e", 100.2), false),
    failed(8_000, 1, {
      requests: [announce(2, { item: item("e", 100.2), playing: false, pressedSince: true })]
    }),
    failed(8_100, 2),
    tick(10_100, {
      requests: [announce(3, { item: item("e", 100.2), playing: false, pressedSince: true })]
    })
  )
  add(
    "A third Device starts while this one gets ready: that one plays",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    received(1_000, status(2, mac({ id: "tv", name: "TV", takeover: 8, item: item("g") })), {
      effects: [{ _tag: "Abandon", id: 1 }, tell("Moved", { name: "TV" })],
      view: { moving: false }
    }),
    event(2_000, { _tag: "Prepared", id: 1 })
  )
  add(
    "A third Device starts while the next Episode gets ready here: that one plays",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(
      1_000,
      { _tag: "Prepared", id: 1 },
      {
        requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 1_000 })]
      }
    ),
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
    received(2_000, status(4, mac({ id: "tv", name: "TV", takeover: 9, item: item("g") })), {
      effects: [{ _tag: "Abandon", id: 3 }, tell("Moved", { name: "TV" })],
      requests: [request(4, "Yield", { takeover: 7, item: item("f", 1) })],
      view: { moving: false }
    }),
    event(2_500, { _tag: "Prepared", id: 3 })
  )
  add(
    "The Episode that plays there is picked from another Playlist, while controlling",
    ...connected(status(1, mac())),
    choose(500, "control"),
    press(1_000, pick(item("e", 20, { playlistId: "walk" })), {
      requests: [command(1_000, 1, pick(item("e", 20, { playlistId: "walk" })))]
    })
  )
  add(
    "A chapter of the Episode that plays there, while controlling",
    ...connected(status(1, mac({ item: item("e", 100, { speed: 1.5 }) }))),
    choose(100, "control"),
    press(
      1_000,
      pick(item("e", 900)),
      { requests: [command(1_000, 1, pick(item("e", 900, { speed: 1.5 })))] },
      { exact: true }
    )
  )
  add(
    "Play, then Play here: it goes on with what is loaded, so nothing was picked",
    ...connected(status(1, mac())),
    loaded(100, item("f", 50)),
    press(1_000, play, {
      view: {
        question: { name: "Mac", sameEpisode: false, here: item("f", 50), there: item() }
      }
    }),
    choose(2_000, "playHere", { effects: [{ _tag: "Prepare", id: 1, item: item("f", 50) }] }),
    event(
      2_100,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item("f", 50), { from: 7, pressed: 2_000, asked: 2_100 })] }
    ),
    answered(
      2_300,
      2,
      { _tag: "Taken", takeover: 8, item: item("f", 50), exact: true, status: status(3, here()) },
      { effects: [start(item("f", 50))] }
    )
  )
  const waits: ReadonlyArray<Step> = [
    ...connected(status(1, mac())),
    loaded(10, item("x", 15)),
    choose(100, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 100.1) }] }),
    event(
      200,
      { _tag: "Prepared", id: 1 },
      {
        requests: [take(2, item(), { continues: true, from: 7, pressed: 100, asked: 200 })]
      }
    ),
    received(220, status(2, here({ takeover: 8 })))
  ]
  const arrived = {
    _tag: "Taken",
    takeover: 8,
    item: item("e", 100.4),
    exact: true,
    status: status(3, here({ takeover: 8, item: item("e", 100.4) }))
  }
  add(
    "A move is cancelled while the other Device stops: what is loaded here stays",
    ...waits,
    choose(250, "cancel", { effects: [{ _tag: "Abandon", id: 1 }] }),
    answered(400, 2, arrived, {
      requests: [announce(3, { takeover: 8, item: item("x", 15), playing: false, pressedAt: null })]
    }),
    press(1_000, play, { effects: [start(item("x", 15))] })
  )
  add(
    "Another Episode is picked while a move waits: it starts when the other Device has stopped",
    ...waits,
    press(250, pick(item("f", 7)), {
      effects: [
        { _tag: "Abandon", id: 1 },
        { _tag: "Prepare", id: 3, item: item("f", 7) }
      ]
    }),
    event(
      300,
      { _tag: "Prepared", id: 3 },
      { requests: [take(4, item("f", 7), { from: 8, pressed: 250, asked: 300 })] }
    ),
    answered(400, 2, arrived),
    answered(
      450,
      4,
      {
        _tag: "Taken",
        takeover: 9,
        item: item("f", 7),
        exact: true,
        status: status(4, here({ takeover: 9, item: item("f", 7) }))
      },
      { effects: [start(item("f", 7), true)] }
    )
  )
  add(
    "The server was put back to an older version: a computer that wakes goes on, as before",
    ...connected(status(1, null)),
    news(1_000, { _tag: "Disconnected" }),
    news(5_000, { _tag: "Connected" }),
    tick(10_000, { view: { available: false } }),
    player(60_000, item(), true),
    player(70_000, item("e", 110), false),
    event(900_000, { _tag: "WantsToResume", reason: "wake" }, { effects: [start(item("e", 110))] })
  )
  add(
    "The app quits while it plays: the last word is that it paused",
    ...playingHere,
    player(10_100, item("e", 110), true, {
      requests: [announce(2, { takeover: 5, item: item("e", 110) })]
    }),
    news(
      12_000,
      { _tag: "Leaving" },
      {
        requests: [announce(3, { takeover: 5, item: item("e", 111.9), playing: false })]
      }
    )
  )
  add(
    "The app quits, and playback wasn't here",
    ...connected(status(1, mac())),
    loaded(5, item()),
    news(10, { _tag: "Leaving" })
  )
  // What an answer says is from when it was sent
  const tv = (more: Json = {}) =>
    mac({ id: "tv", name: "TV", takeover: 9, item: item("g"), ...more })
  const taken = (value: Json, more: Json = {}) => ({
    _tag: "Taken",
    takeover: 8,
    item: value,
    exact: true,
    status: status(3, here({ takeover: 8, item: value, ...more }))
  })
  add(
    "A third Device took over before the answer to a move got here: nothing starts",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(
      200,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 200 })] }
    ),
    received(500, status(4, tv())),
    answered(850, 2, taken(item("e", 100.2)), {
      effects: [{ _tag: "Abandon", id: 1 }, tell("Moved", { name: "TV" })],
      // The TV may wait for the place.
      requests: [request(3, "Yield", { takeover: 8, item: item("e", 100.2) })],
      view: playingOn({ device: other(500, { id: "tv", name: "TV", item: item("g") }) })
    }),
    tick(1_000)
  )
  add(
    "The same with sound that has started here: it stops",
    ...playingHere.slice(0, 4),
    received(150, status(3, mac())),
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
        effects: [{ _tag: "PauseAndReport" }, tell("Moved")],
        view: playingOn({ device: other(150) })
      }
    ),
    event(
      250,
      { _tag: "Yielded", item: item("e", 100.2) },
      { requests: [request(2, "Yield", { takeover: 5, item: item("e", 100.2) })] }
    )
  )
  const rewinds = (at: number, id: number, place: number) =>
    event(
      at,
      { _tag: "WantsToRewind", playlistId: "default" },
      {
        requests: [
          take(id, item("e", place), { continues: true, playing: false, from: 7, pressed: at })
        ]
      }
    )
  add(
    "The same with a Rewind: it is done, and nothing starts",
    ...connected(status(1, mac())),
    rewinds(1_000, 1, 101),
    received(1_300, status(4, tv())),
    answered(1_400, 1, taken(item("e", 101.2), { state: "paused" }), {
      effects: [rewind()],
      requests: [request(2, "Yield", { takeover: 8, item: item("e", 101.2) })],
      view: playingOn({ device: other(1_300, { id: "tv", name: "TV", item: item("g") }) })
    })
  )

  // Each Playlist has its own place for an Episode
  const walk = (position: number, more: Json = {}) =>
    item("e", position, { playlistId: "walk", ...more })
  add(
    "The same Episode in another Playlist starts at its own place, not where it was paused",
    ...connected(status(1, mac({ state: "paused", item: item("e", 1_200) }))),
    press(1_000, pick(walk(60)), {
      effects: [start(walk(60), true)],
      requests: [take(1, walk(60), { pressed: 1_000 })]
    })
  )
  add(
    "So does one outside any Playlist",
    ...connected(status(1, mac({ state: "paused", item: item("e", 1_200) }))),
    press(1_000, pick(item("e", 60, { playlistId: null })), {
      effects: [start(item("e", 60, { playlistId: null }), true)],
      requests: [take(1, item("e", 60, { playlistId: null }), { pressed: 1_000 })]
    })
  )
  add(
    "The Episode that plays here is picked from another Playlist: it goes to the place there",
    ...playingHere,
    press(5_000, pick(walk(60)), { effects: [start(walk(60), true)] })
  )
  add(
    "It plays elsewhere from another Playlist: that is another one, and has its own place here",
    ...connected(status(1, mac())),
    press(1_000, pick(walk(60)), {
      view: {
        question: { name: "Mac", sameEpisode: false, here: walk(60), there: item() }
      }
    }),
    choose(2_000, "playHere", { effects: [{ _tag: "Prepare", id: 1, item: walk(60) }] }),
    // Another place of the one that plays there says nothing about this one.
    player(2_050, item("e", 700), false),
    player(2_060, item("e", 800), false),
    event(
      2_100,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, walk(60), { from: 7, pressed: 2_000, asked: 2_100 })] }
    ),
    answered(2_300, 2, taken(walk(60)), { effects: [start(walk(60), true)] })
  )
  add(
    "Or it is played there, from its place in that Playlist",
    ...connected(status(1, mac())),
    press(1_000, pick(walk(60))),
    choose(2_000, "playThere", { requests: [command(2_000, 1, pick(walk(60)))] })
  )
  add(
    "It is picked from another Playlist during a move: it takes the place of the move",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    press(100, pick(item("e", 3))),
    press(200, pick(walk(60)), {
      effects: [
        { _tag: "Abandon", id: 1 },
        { _tag: "Prepare", id: 2, item: walk(60) }
      ]
    })
  )
  add(
    "The other Device went on to another Playlist while this one got ready: its place there counts",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(
      200,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 0, asked: 200 })] }
    ),
    answered(400, 2, taken(walk(60)), {
      effects: [
        { _tag: "Abandon", id: 1 },
        { _tag: "Prepare", id: 3, item: walk(60) }
      ]
    }),
    event(600, { _tag: "Prepared", id: 3 }, { effects: [start(walk(60))] })
  )
  add(
    "Another Playlist's place is loaded here: Continue here takes the one of the Device that stopped",
    ...connected(status(1, mac({ state: "lost", reachable: false, itemAgoMillis: 60_000 }))),
    loaded(100, walk(95)),
    press(
      1_000,
      { _tag: "Seek", position: 700 },
      { effects: [{ _tag: "Do", button: { _tag: "Seek", position: 700 } }] }
    ),
    choose(2_000, "continueHere", {
      effects: [start(item())],
      requests: [take(1, item(), { pressed: 2_000 })]
    })
  )
  add(
    "A chapter of the Episode in another Playlist, while controlling: it plays there from that one",
    ...connected(status(1, mac())),
    choose(100, "control"),
    press(
      1_000,
      pick(walk(900)),
      { requests: [command(1_000, 1, pick(walk(900)))] },
      { exact: true }
    )
  )
  const offer = { id: 3, name: "Mac", episodeId: "e", playlistId: "default", position: 900 }
  add(
    "A jump that was offered in one Playlist isn't made in another",
    ...playingHere,
    received(1_000, status(3, here({ takeover: 5 }), { offer })),
    player(2_000, walk(60), true, {
      requests: [announce(2, { takeover: 5, item: walk(60) })]
    }),
    choose(2_100, "jump", { view: { offer: null } })
  )

  // Presses that overtake a move
  add(
    "Play was pressed there since a move began: the Take says which press the person had seen",
    ...connected(status(1, mac())),
    choose(1_000, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item("e", 101) }] }),
    received(1_500, status(2, { ...mac({ item: item("f") }), press: 200 })),
    event(
      1_600,
      { _tag: "Prepared", id: 1 },
      { requests: [take(2, item(), { continues: true, from: 7, pressed: 1_000, asked: 1_600 })] }
    ),
    answered(
      1_700,
      2,
      {
        _tag: "Superseded",
        takeover: 6,
        status: status(2, { ...mac({ item: item("f") }), press: 200 })
      },
      { effects: [{ _tag: "Abandon", id: 1 }, tell("Moved")], view: { moving: false } }
    )
  )

  // The headphones are pulled out
  const lost = (at: number, expected?: Expected) => event(at, { _tag: "OutputLost" }, expected)
  add(
    "A phone call ends, and the headphones are pulled out before the server answers: no sound",
    ...interrupted(20_000),
    lost(20_100),
    answered(20_200, 3, {
      _tag: "Announced",
      status: status(4, here({ takeover: 5, state: "paused" }))
    }),
    tick(23_000),
    press(30_000, play, { effects: [start(item("e", 101))] })
  )
  add(
    "The headphones are pulled out before a call ends without a network: no sound either",
    ...interrupted(20_000),
    failed(21_000, 3),
    news(21_000, { _tag: "Disconnected" }),
    lost(22_000),
    tick(23_000)
  )
  add(
    "The headphones are pulled out during a move: it ends",
    ...waits,
    lost(250, { effects: [{ _tag: "Abandon", id: 1 }], view: { moving: false } }),
    answered(400, 2, arrived, {
      requests: [announce(3, { takeover: 8, item: item("x", 15), playing: false, pressedAt: null })]
    })
  )
  add(
    "The headphones are pulled out while it plays, or before the first sound: it pauses",
    ...playingHere,
    lost(1_000, { effects: [{ _tag: "Do", button: pause }] }),
    player(1_050, item("e", 101), false, {
      requests: [announce(2, { takeover: 5, item: item("e", 101), playing: false })]
    }),
    press(2_000, play, { effects: [start(item("e", 101))] }),
    lost(2_010, { effects: [{ _tag: "Do", button: pause }] })
  )
  add(
    "The headphones are pulled out while another Device is controlled: that one plays on",
    ...connected(status(1, mac())),
    loaded(10, item("x", 15)),
    choose(100, "control"),
    lost(1_000, { view: playingOn({ controlling: true }) })
  )

  // Every Rewind ends
  const dropped = { _tag: "RewindDropped", playlistId: "default" }
  add(
    "The app was suspended while a Rewind waited: it is dropped, and the app is told",
    ...connected(status(1, mac())),
    rewinds(1_000, 1, 101),
    tick(6_000, { effects: [dropped, tell("NoAnswer")] }),
    failed(6_100, 1),
    // Nothing was rewound, so the place there still counts.
    received(6_200, status(4, mac({ state: "paused", item: item("e", 105) })), {
      requests: [announce(2, { playing: false, pressedAt: null, pressedSince: false })]
    }),
    press(6_300, pick(item("e", 90)), {
      effects: [start(item("e", 105), true)],
      requests: [take(3, item("e", 105), { pressed: 6_300 })]
    })
  )
  add(
    "The other Device doesn't stop: the Rewind is done after 4.5 seconds",
    ...connected(status(1, mac())),
    rewinds(1_000, 1, 101),
    tick(5_499),
    tick(5_500, { effects: [rewind()] }),
    failed(9_000, 1)
  )
  add(
    "Two Rewinds of one Playlist wait together, and one of another Playlist doesn't",
    ...connected(status(1, mac())),
    rewinds(1_000, 1, 101),
    event(1_100, { _tag: "WantsToRewind", playlistId: "default" }),
    event(1_200, { _tag: "WantsToRewind", playlistId: "walk" }, { effects: [rewind("walk")] }),
    answered(1_400, 1, taken(item("e", 101.2), { state: "paused" }), {
      effects: [rewind(), rewind()],
      requests: [announce(2, { takeover: 8, playing: false, pressedAt: null })]
    })
  )
  add(
    "A Rewind while a move waits for the other Device to stop: it waits for that too",
    ...waits,
    event(
      250,
      { _tag: "WantsToRewind", playlistId: "default" },
      { effects: [{ _tag: "Abandon", id: 1 }] }
    ),
    answered(400, 2, arrived, {
      effects: [rewind()],
      requests: [announce(3, { takeover: 8, item: item("x", 15), playing: false, pressedAt: null })]
    })
  )
  add(
    "The app stops while a Rewind waits",
    ...connected(status(1, mac())),
    rewinds(1_000, 1, 101),
    news(
      1_100,
      { _tag: "Leaving" },
      {
        effects: [dropped],
        requests: [announce(2, { playing: false, pressedAt: null, pressedSince: false })]
      }
    )
  )

  // Late, and nothing said so before
  add(
    "The audio is ready after 30 seconds, and nothing had noticed the time: the move is given up",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    event(
      30_000,
      { _tag: "Prepared", id: 1 },
      {
        effects: [{ _tag: "Abandon", id: 1 }, tell("CannotPlayHere", {})],
        view: { moving: false }
      }
    )
  )
  add(
    "Play is pressed again after a move had its time: that is a new press",
    ...connected(status(1, mac())),
    choose(0, "moveHere", { effects: [{ _tag: "Prepare", id: 1, item: item() }] }),
    press(31_000, pick(item("e", 40)), {
      effects: [{ _tag: "Abandon", id: 1 }, tell("CannotPlayHere", {})],
      view: {
        moving: false,
        question: { name: "Mac", sameEpisode: true, here: item("e", 40), there: item() }
      }
    })
  )
  add(
    "The app was suspended after a call ended: it stays silent",
    ...interrupted(20_000),
    tick(25_000),
    answered(25_100, 3, {
      _tag: "Announced",
      status: status(4, here({ takeover: 5, state: "paused" }))
    })
  )

  // An older version again
  const older = (at: number): ReadonlyArray<Step> => [
    news(at, { _tag: "Disconnected" }),
    news(at + 100, { _tag: "Connected" })
  ]
  add(
    "The server was put back to an older version: only the Library's places count",
    ...connected(status(1, mac({ state: "paused", item: item("e", 1_200) }))),
    ...older(100),
    tick(5_200, { view: { available: false } }),
    loaded(5_300, item("e", 1_190)),
    press(5_400, play, { effects: [start(item("e", 1_190))] })
  )
  add(
    "Also when a press comes before that was noticed, and nothing is asked",
    ...connected(status(1, mac())),
    ...older(100),
    press(5_200, pick(item("e", 1_190)), { effects: [start(item("e", 1_190), true)] })
  )
  add(
    "A connection that only broke keeps what was said",
    ...connected(status(1, mac({ state: "paused", item: item("e", 1_200) }))),
    ...older(100),
    tick(5_099),
    press(5_099, pick(item("e", 1_190)), { effects: [start(item("e", 1_200), true)] })
  )
  return { device: { deviceId: "phone", instance: "tab" }, cases }
}

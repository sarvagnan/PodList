# Playing across Devices

**Status: agreed by the owner on 26 Dec 2026. The server, the protocol (version 13) and the shared library are built. So are the web app, the GPUI desktop app, Android, and the Mac, iPhone and iPad apps: [in the Apple apps](#in-the-apple-apps). Every app follows [What an app has to do](#what-an-app-has-to-do). Electron hides the feature: it is being retired.**

Tracked in `pod-apx.31.3` (move), `pod-apx.31.4` (control), `pod-apx.31.8` (live connection) and `pod-uijz` (shared settings).

## What happened before protocol 13

- The Library was shared, but no Device knew whether another was playing. Two could play at once.
- A playing Device reported its Position every 15 seconds. It kept its own Episode even if the Cursor moved on another Device. A paused Device followed the newest State.
- Two Devices playing the same Entry overwrote each other's Position. The newest listen won.
- The web app heard about changes at once. The Apple apps asked once a minute, so what they showed could be over a minute old.
- A speed picked in the player and a sleep timer stayed on the Device where they were set.

## What it should do

One Device plays at a time: the **Playing Device**. The others show it in the playback bar, for example "Playing on Pixel", with two choices:

- **Control:** the buttons here work the other Device. Sound stays there.
- **Move here:** the other Device pauses and this one goes on from the same place.

Opening the app never interrupts with a dialog. The choice appears only when a person presses Play here while another Device plays.

A press that can't show a question (headphones, media keys, lock screen, car, Siri, Shortcuts, MCP, command line) means this Device, so it moves playback here. While this Device is controlling another, those keys control the other.

## Can the other Device be reached?

The server decides, from a connection each Device keeps open while it plays or is on screen.

| State | How we know | Offered |
| --- | --- | --- |
| **Playing, connected** | Answered in the last 30 seconds | Control, Move here |
| **Playing, lost** | Was playing, then stopped answering | Continue here, from its last known place. Says when it was last heard |
| **Paused, connected** | Said it paused, still answering | Play here. Control only if this Device was already controlling it |
| **Paused, gone** | Paused, then closed or suspended | Play here. No question |
| **Old version** | Reports Positions but never connects | "Played on Pixel 2 minutes ago". No Control |
| **Server not reachable from here** | This Device is offline | Plays here at once. Settled on reconnecting, see below |

An iPhone or iPad is reachable while it plays. iOS suspends the app soon after a pause, so a phone paused from afar usually can't be started again from afar. The controls then change to **Play here**. This needs checking on a real device. Android has a similar but longer limit. A Mac stays reachable while awake.

## Moving, step by step

1. This Device gets the audio ready first. If it can't be played here, the other keeps playing and this one says why.
2. It asks the server to become the Playing Device.
3. The server tells the other Device to stop. It pauses, saves its Position and listening time, and answers with its exact place.
4. This Device starts there, with the same Entry, speed and sleep timer.
5. With no answer in 3 seconds, this Device starts from the last known place. That can repeat a few seconds, and never skips any. The other pauses as soon as it is heard from.

## Cases

| Case | Result |
| --- | --- |
| Play on the same Episode that plays elsewhere | Ask: Move here, or Control |
| Play on a different Episode, or on the same one in another Playlist | Ask: play it here (the other pauses), or play it there |
| Two Devices press Play together | The server takes them in order. The later one plays, the earlier one pauses |
| The other Device played offline and reconnects while this one plays | The latest press of Play keeps playing and the other pauses and says why. If the two places differ by more than a minute, the other place is offered as a jump |
| Both offline from each other | Both can play. Settled as above on reconnecting. Listening time from both is kept, as now |
| Server restarts | Playing Devices announce themselves again. Nothing stops |
| The other Device crashes, sleeps or runs out of battery | Becomes "lost" after 30 seconds, then Continue here |
| A Mac wakes and wants to go on, but playback has moved | Stays paused |
| A phone call or alarm ends after playback has moved | Stays paused |
| The headphones are pulled out during a call, just after it, or while playback moves here | Stays silent. It would come out of the speaker |
| A press arrives late | Dropped 5 seconds after it was made, wherever it waited. A Device must never start making noise minutes later |
| A command meant for an earlier Episode | Refused, and the controls refresh |
| Two Devices control the same one | Allowed. Commands are taken in order and both see the result |
| A browser tab refuses to start sound | The controlling Device says that the browser needs a click |
| Several tabs of one browser | One Device, as now |
| The Device is removed from the server | Its connection closes. It can't be controlled, and vanishes from the bar |
| A Standalone Device | Nothing changes. There is no server to ask |
| The server is older, or was rolled back | The whole feature hides. Playing works as today |
| The Episode ends while controlled | The other Device goes on with the Playlist, and the controls follow |
| Rewind here while another Device plays that Playlist | The other pauses first, so its next report can't undo the Rewind |

Only the Playing Device counts listening time, so controlling never counts twice.

### Settled while building it

The simplest safe behaviour, where the cases above left something open.

| Case | Result |
| --- | --- |
| Playback moves away from a Device that isn't connected | Nobody waits for it. The move is done at once, and it hears of it when it comes back |
| Play while the other Device is paused or lost | Plays here without a question. A place that the person chose, like a Chapter, stays that place. Otherwise the newest place counts, see the next row |
| The same Episode in two Playlists | Two Entries, each with its own Position ([ADR 0001](../adr/0001-position-is-per-entry.md)). A place in one says nothing about the other: not which is the newest, not for Move here, Continue here, the question or the jump. An Episode outside a Playlist is a third place. Only a command goes by the Episode alone: a Pause for what somebody hears is right, whichever Playlist it plays from by now |
| Which place is the newest | What was heard here, a seek and a Rewind here count from that moment. The other Device's place counts if it is newer and it stopped less than 2 minutes ago: by then the Library here has synced. If the Library is behind by 20 seconds of audio or less, that is the same listening saved a little earlier, and the other place counts at any age. Continue here follows the same rule |
| A question stands for a while, and the place of that Episode changes elsewhere meanwhile | The place from when Play was pressed counts, or the newer one if that Episode is loaded here, paused. If the other Device got to that Episode itself, it goes on there |
| A Device listened without a connection | The server takes the newer place from its synced Positions, so the bar and Continue here on every Device have it too. After a Rewind the Library's places count |
| Another Device was further along, and this one won | Only the winner offers the jump, only for the same Entry, and only if the places are over a minute apart |
| Two presses close together, and one Device was cut off meanwhile | It says whether Play was pressed there since it last held playback. If not, the order the server saw counts, not an age that a slow network made look younger |
| A Device reconnects while it plays, and the winner has paused since | A Device that playback was moved away from pauses. Only a new press of Play takes playback back. One that never held playback goes on: nothing else plays then |
| Play was pressed here before the server heard of a newer press elsewhere | The newer press wins, whichever arrives first. A Device tells the time of a press by the server's clock, so its own clock doesn't matter |
| Play here, then Pause before the server has answered | It is told that this Device paused, also when the answer got lost |
| An app crashed while it played and was opened again, or its tab was closed and another is open | Shown as paused after 5 seconds, not as playing or lost |
| Another tab of the same browser plays | Moves here without a question, as now |
| The app was killed while it played, or the page reloaded | Nobody is left to move from. Play starts at once, at the newest place known here: the stored one, or up to 20 seconds further if the server had heard that |
| A command arrives twice, or the answer to it gets lost | Each is given out once. A person can press again |
| A Device takes long to fetch its commands | The time that took counts towards the 5 seconds |
| The answer to a move takes over 5 seconds | The move is given up and says that the other Device didn't answer. If it had stopped by then, it stays paused |
| The audio takes over 30 seconds to get ready | The move is given up, and the other Device goes on. Until then "moving" shows that it is on its way, and it can be cancelled. The 5 seconds of a press count from when the audio is ready |
| Playback was moved here, and moved on to a third Device before the answer got here | Nothing starts. What was said last is newer than the answer, so this Device only says where it moved to |
| Play is pressed on the other Device during a move, for the same Episode or another | That press is later, so it wins: it plays there, and this one says so. The server gives every press on the Playing Device a number (`press`), and a move names the one it saw. The takeover number stays, so commands on their way and a Device that controls it stay right. A move begun after that press wins again |
| Play is pressed on a Device just as playback moves away from it | It asks the server which press was later before it stops. Both can sound for that moment, as when two press Play together |
| The other Device goes on to its next Episode during a move | The next one is made ready here, then starts. Next, pressed there, counts the same: nobody pressed Play |
| Playback moves to a third Device during a move | That one plays, this one says so, also while the audio still gets ready here |
| Another Episode is picked here during a move | It replaces the move without a question, and starts when the other Device has stopped |
| A move is cancelled while the other Device stops | That one stays paused. What was loaded here stays loaded |
| Play is pressed before the server has answered, just after launch | Plays here at once, as when offline. The latest press wins |
| Another Episode is picked from afar | A sleep timer with a time that runs there goes on, as when it is picked there. "End of Chapter" and "end of Episode" end with the Episode before |
| The Episode that already plays here is picked in a list | It goes on where it is: the place in the Library is up to 15 seconds old, or from another Device. A place that the person chose still counts |
| A move is ready, the Library has a newer place meanwhile, and nothing plays any more or nobody says where the other Device stopped | The newer place counts, for example after a Rewind elsewhere |
| The server is gone, or has just restarted, when a move is ready | It goes on where the other Device was last heard. That can repeat what played since, and skips nothing |
| The connection breaks | What was known counts for another 10 seconds. After that this Device is offline and the feature hides. The place it last heard of still counts, if it is the newest |
| The app was suspended for 5 seconds or more just as it wanted to go on after a call | Stays paused |
| A phone call ends, and the server can't be reached | Goes on, as now: a phone without a network must not stay silent |
| A computer wakes, and the server doesn't answer within 3 seconds | Stays paused |
| A Device pauses and leaves the screen | Stays connected for a minute, so it can be started from afar for that long |
| A Device from before version 13 plays | "Played on Pixel 2 minutes ago", for an hour. Its Positions are all that is known, so it can't be paused from here |
| Rewind while the other Device plays that Playlist | This Device takes over, paused. Then it rewinds, after 4.5 seconds at most |
| A Rewind waited for over 5 seconds, because the app was suspended or its tab hidden | Dropped like any press that is over 5 seconds old. Nothing is recorded, and the app says that the other Device didn't answer |
| Several Rewinds while the first still waits | They wait together, and each one goes on or is dropped. One of a Playlist that nobody else plays goes on at once |
| Play here while a Rewind waits for the other Device | Does nothing. The places change with the Rewind, so an older one would be saved again |
| A jump or a Rewind here during a move | The jump does nothing: the place is only known when playback is here. A Rewind of that Playlist ends the move, and waits for the other Device to stop if it was asked to already |
| A Chapter of the same Episode is chosen while controlling | The other Device plays from there |
| The same Episode is picked from another Playlist while controlling | The other Device plays it there, from its place in that Playlist |
| The server is put back to an older version | Noticed 5 seconds after connecting. From then on everything is as before, also after a wake. What the newer server said last is forgotten, so the Library's places count. A connection that only broke keeps it |
| Something arrives after its deadline, before the app's clock has rung for it | The deadline counts: audio that got ready after 30 seconds moves nothing |
| An app quits, or changes its server, while playback is there | It says that it paused. It waits for that for 1 second at most |
| More than 16 commands wait for a Device | The next is refused, as if it didn't answer |

One consequence needs care when this is released. "Older apps go on working" holds for playing, but not for syncing: as soon as one Device has saved or carried over a Play choice, apps from before version 13 stop syncing until they are updated, and say so ([ADR 0014](../adr/0014-versioned-sync-and-safe-refusals.md)). That is the rule for every new operation. So release the apps together with the server.

## How it is built

- The server keeps the Playing Device in memory: Device, Entry, Position, speed, sleep timer, playing or paused, and a number that rises with every takeover. It is not part of the synced operations, so it adds nothing to the Library.
- It uses the server's existing live connection. The Apple, Android and desktop apps start using it too, so changes also arrive at once instead of within a minute.
- The rules go in the shared Rust library with fixtures. Each app adds only its buttons and its player's pause and start.
- This is a new protocol version. The server is updated first, and older apps go on playing. Syncing is another matter, see [above](#settled-while-building-it).
- Phones keep the connection only while playing or on screen, for the battery.

Not included: volume from afar, two Devices playing in step, and waking a sleeping Device.

How the parts fit:

- `POST /api/playing` carries everything a Device says. The live connection only delivers, so it stays read-only with small limits. [Protocol](../protocol/README.md#the-playing-device).
- [wire.rs](../../packages/core/src/domain/playing/wire.rs) has the messages, [hub.rs](../../packages/core/src/domain/playing/hub.rs) the server's rules and [device.rs](../../packages/core/src/domain/playing/device.rs) those of a client. None has a clock or a network, so [playing-device.json](../../packages/domain/protocol/playing-device.json) tests the client's in Rust, TypeScript, Swift and Kotlin.
- [playing_together](../../packages/core/tests/playing_together) runs both sides with a pretend network, Library and clock: every case that went wrong once, and random people with three Devices.
- [playing.rs](../../packages/core/src/sync/playing.rs) brings a client's rules the live connection, with the certificate check that HTTP uses. The web app has [its own](../../packages/web/src/platform/Playing.ts) around the same rules.
- [Tests with two and three clients](../../packages/server-rust/tests/playing.rs) run against the real server over real sockets.

## What an app has to do

The library decides, the app plays. An app says what happened, and does what it is told.

**A press never starts sound by itself any more.** The app sends it, and `Start` comes back: at once in the usual case, after the question or the move otherwise. This is the same without a server, so there is one way of playing.

### Set up

| | Apple and Android | GPUI | Web |
| --- | --- | --- | --- |
| Make it | `library.playing(server, deviceId, host)` on `CoreLibrary` | `PlayingClient::start(server, device_id, host)` in `podlist_core::sync`, by the [session](../../packages/core/src/session/runtime/across.rs) | `new PlayingClient({ core, deviceId, host })` in `platform/Playing.ts`, by [Playback](../../packages/web/src/playback/Playback.ts), which gives it to the data layer |
| Say something | `playing.send(event)` | `client.send(event)` | `client.send(event)` |
| Be told | `CorePlayingHost`: `perform(effect)`, `show(view)`, `syncWanted()` | `PlayingHost`, the same three | `perform(effect)`, `show(view)`. Changes of the Library already come through the data layer |
| End it | `playing.stop()`, or `finish(waitMillis)` when the app quits | `client.stop()`, or `finish(wait)` when the app quits | `client.stop()`, before the data layer closes the connection |
| Answer a tool | | `client.then(done)` runs once what follows from everything said so far is known | |

- One for the whole app, made when a profile opens. Stop it and make another when the server or the Device's id changes. `server` is none in Standalone.
- `send` never blocks. The host is called on a thread of the library: hand each call to the main thread **in the same order**, and return. On the web, effects are carried out inside `send`, so a `Start` is still inside the click that asked for it.
- `syncWanted`: run the ordinary sync now. If one is running, run another after it. Keep the timer as it is, for when there is no connection.
- Before quitting: pause, send `Player` with `playing: false`, then `finish(wait)`. That tells the server, so it can block: usually for a moment, and `wait` at most (never over 5 seconds on Apple and Android). 2 to 3 seconds suit a slow network. It returns at once when playback isn't here. `stop()` is the same with 1 second at most, for a change of server. After either returns the host hears nothing more. Both may be called from within a call to the host, and then don't wait. On the web `stop()` never blocks, and it can be called on `pagehide` when the page isn't kept (`event.persisted` is false).

### Events to send

| Event | When |
| --- | --- |
| `OnScreen(visible)` | At launch, and when the app comes on screen or leaves it. Nothing connects before this or a press |
| `Player(item, playing)` | Whenever the player changes: another Episode, play, pause, seek, speed, sleep timer, end. Every 10 seconds while it plays. At launch with the Episode that is loaded, paused. `playing` is what the listener wants, so it stays true while buffering. The next Episode of the Playlist starting by itself is only this |
| `Press(button, canAsk, exact)` | A person works playback in any way. `Play` goes on with what is loaded, `PlayEntry(item)` plays something picked, with the place, speed and sleep timer it would have here. `canAsk` is false for headphones, media keys, the lock screen, the car, Siri, Shortcuts, MCP and the command line. `exact` is true when the person chose the place: a Chapter, a time in a link, a Timeline point. A seek or skip while paused is a press too: that is how the library knows that the place here is newer than another Device's |
| `Choose(choice)` | A button of the bar or the question, see below |
| `Prepared(id)`, `PrepareFailed(id)` | The answer to `Prepare` |
| `StartFailed(needsClick)` | The sound of `Start` didn't come |
| `Yielded(item)` | The answer to `PauseAndReport`, with the exact place |
| `WantsToResume(reason)` | Instead of playing when a call or another app's sound ends (`interruption`), or the computer wakes (`wake`). Pause and send `Player` when it begins |
| `OutputLost` | The headphones were pulled out or switched off, or the speaker went away. Also while nothing plays here, and above all then: it ends a wish to go on and a move. It never pauses a Device that is controlled |
| `WantsToRewind(playlistId)` | A person chose Rewind, before anything is recorded. Exactly one `Rewind` or `RewindDropped` with this Playlist follows |

An `item` is the Episode, its Playlist (none if it plays outside one), the Position in seconds, the duration, the speed it plays at and the sleep timer.

### Effects to carry out

| Effect | What to do |
| --- | --- |
| `Prepare(id, item)` | Load it in a second player and buffer at that place, without sound. What is loaded now stays. If the Episode isn't in the Library here yet, sync first. Then answer |
| `Start(item, picked)` | Start sound, with exactly this Episode, place, speed and sleep timer. Use what was prepared. Set the speed for this Episode only, without saving it. If `picked`, record what Play records today: the Entry's place and the Cursor. Otherwise record nothing |
| `Abandon(id)` | Throw away what was prepared |
| `PauseAndReport` | Pause, save the Position and listening time as on any pause, sync, and switch the sleep timer off. Then `Yielded`, with the sleep timer as it was before: it goes along |
| `Do(button)` | What this button does on this Device today: `Pause`, `Seek`, `Skip`, `Next`, `Previous`, `SetSpeed`, `SetSleep`. While paused it doesn't start sound. After a `Pause`, the others are told at once that it is paused; if `Player` hasn't said so within a second, they are told that it plays on |
| `Rewind(playlistId)` | Go on with the oldest Rewind of this Playlist that waits |
| `RewindDropped(playlistId)` | Forget that one and record nothing. `Tell` says why. An app that ends its rules, for a change of server or on quitting, drops those that still wait itself |
| `Tell(message)` | Say it once, briefly |

**Only `Start` starts sound.** Nothing else in the app may: not a sync, a wake, a route change or the end of a call. An Episode that plays may go on to the next one.

| Message | For example |
| --- | --- |
| `Moved(name)` | Now playing on Pixel |
| `CannotPlayHere` | This episode can't be played here |
| `CannotPlayThere(name)` | Pixel can't play this episode |
| `NeedsClick(name)` | Click Play in Chrome on Pixel first |
| `Changed(name)` | Pixel is playing something else now |
| `NoAnswer(name)` | Pixel didn't answer |

### What to show

`show(view)` comes with every change, and `view()` has the last one. Its times are milliseconds since 1970.

| View | Show |
| --- | --- |
| `available` is false | Nothing of this feature |
| `bar`: `Nothing` | This Device's own player |
| `bar`: `PlayingOn(device, …)` | "Playing on Pixel", the Episode and its Position. **Move here** sends `moveHere`. **Control** sends `control`, and is off when `canControl` is false |
| The same, with `controlling` | The buttons show that Device's Episode, `playing`, speed and sleep timer. Send every press as usual: it goes there. `waiting` shows that it wasn't done yet. Show Play or Pause as pressed until then, or a quick second press repeats the first. Go by the same value for what is shown and for what the next press means. It ends when `waiting` does, when another Entry plays there or the Device isn't controlled any more, and after half a second if `waiting` never came. **Stop controlling** sends `releaseControl` |
| `bar`: `Lost(device)` | "Pixel stopped answering", when it was last heard (`heardAt`), and **Continue here**, which sends `continueHere` |
| `bar`: `RecentlyPlayed(name, …)` | "Played on Pixel 2 minutes ago", quietly. This Device's own player stays |
| `question`, `sameEpisode`: the same Entry | "Playing on Pixel": **Move here** (`moveHere`), **Control** (`control`), Cancel (`cancel`) |
| `question`, another Entry | "Pixel is playing": **Play here** (`playHere`), **Play on Pixel** (`playThere`), Cancel (`cancel`) |
| `moving` | That playback is on its way here. A press of Pause or `cancel` stops it |
| `offer` | "Jump to 34:10, from Pixel": `jump` or `dismissJump` |

The web and GPUI apps show it like this:

- A line above the player's buttons, in the bar and in Now Playing, says who plays and has the choices. Until the other Device is controlled, the player has no transport buttons, speed or sleep timer, and its seek bar only shows the Position. A button that does nothing would be worse than none.
- Rows and the Playlists' status say "playing" only for what plays here or is controlled from here.
- "Played on Pixel 2 minutes ago" takes the place of the podcast name, so it needs no line. Only the web bar on a phone gives it one: beside the buttons, the name would be cut off.
- The symbol of a Device follows its kind, and its name for an iPhone or iPad: [those say `desktop`](#in-the-apple-apps).
- Messages use the app's ordinary short notices.
- A pick that can't be saved, as when the web app is offline, plays nothing. The app says so and sends `StartFailed`, so no other Device takes this one for playing. What was loaded before stays.

### Media keys and the system's controls

While another Device is controlled, Media Session in the browser and the system's media controls on the desktop show **that Device's Episode, with "On Pixel" for the artist, and never as playing**. The web app has to say so itself: Safari can stay at "playing" when the sound here ended only a moment ago. The keys are sent only to an app that shows something there, so showing nothing would lose them. Saying "playing" would claim that the sound comes from here. As the system then thinks that nothing plays, it may only ever send Play, so Play and Pause both switch the other Device between playing and paused. When another Device plays but isn't controlled, they go on showing this Device's own Episode, paused, and Play moves playback here.

While the other Device plays, its Position now is `item.position + (now − asOf) ÷ 1000 × item.speed`, up to the duration.
A question that is gone from the view was settled: close it.

### Settings

- "Play puts an Episode", "Playing from a Playlist" and "Resume with context": [the steps for the change to shared ones](../protocol/client-duties.md#play-choices-from-before-they-were-shared).
- A speed picked in the player: [saved for all podcasts, or this one](../protocol/client-duties.md#3-report-position-and-played). While controlling, only send `SetSpeed`: the other Device saves it for the Podcast if that has a speed of its own, and otherwise for all.
- A speed saved on another Device, for all podcasts or for the Podcast that is loaded here, counts here at once. The speed menu then shows whose it is, so the next one is saved for the same.
- The command-line tool, MCP and the desktop's menu bar can't ask what a speed is for. They change whichever one what is playing goes by.

### The GPUI desktop app

- `OnScreen(true)` for as long as it runs: a computer keeps PodList going behind other windows or without one, so it can be reached. Coming to the front sends it again, which checks a connection that may be dead.
- One live connection brings both who plays and changes of the Library. Without it, the app syncs every 5 minutes, and 15 to 60 seconds after a sync that failed.
- It knows that the computer slept when the clock on the wall ran 10 seconds ahead of the steady one. It then pauses before it asks to go on.
- A paused Entry follows a Position that another Device reported, as in the web app, so Play goes on at the right place.
- Quitting waits at most 1.5 seconds for the server to hear of the pause.
- **While another Device plays and isn't controlled, only Play works here.** The menus switch off Stop, Back, Forward, the Chapters, speed and the sleep timer, and the session ignores them from anywhere else: the arrow keys, the media keys and the system's controls. They would change an Episode that nobody sees. During a move, Stop and Pause end the move.
- Play asks about what the bar shows. Space, the menus and Play for the Active Playlist ask the same.
- `podlist play` and `podlist pause`, and the same tools of MCP, do what they say, also for a controlled Device. Only the media keys switch, see [above](#media-keys-and-the-systems-controls). While another Device is only watched, `play` moves playback here, and the tools for seeking, skipping and speed answer that the Episode plays there.
- It doesn't know when headphones are pulled out: the sound goes to the system's output of the moment, and nothing pauses for that. So it never sends `OutputLost`. The web app doesn't either: a browser pauses a page that plays by itself, and tells one that is silent nothing without the right to use the microphone.
- Play in the Dock menu and the Jump List moves playback here without a question, as the window may be hidden.
- A Play choice made before the server has said its version is kept as one that nobody has heard yet. If the server shares choices, it is recorded as a new choice, not as one from before they were shared. This also holds after a restart.
- The rules and the player live in the session, so MCP and the command-line tool go through them too. Such a call is answered when it is known what became of it.

## In the Apple apps

How each screen looks is in [mac.md](mac.md#player-bar), [iphone.md](iphone.md#listening) and [ipad.md](ipad.md). These rules hold in all three, and in CarPlay as far as it uses the same player.

- `PlayingDevice` is the host of the library's rules, and `PlaybackController` the only one that starts sound, in answer to `Start`. Rows, buttons, media keys, headphones, Siri, Shortcuts, widgets, controls, CarPlay, Spotlight, MCP and the command-line tool all end up there as a `Press`.
- Without the shared library (Apple TV, or `useSharedLibrary` off) there is no `PlayingDevice`. Playing works as before.
- **While another Device plays, only Play works here** until this Device controls it. Skip, seek, speed and sleep would otherwise change a player that nobody sees. The keys that can't show a question act on the Episode that is loaded here.
- **The system's Now Playing display** stays empty of the other Device's Episode while it only plays there. While controlling, it shows that Episode, with “on Pixel” after the podcast's name. The system sends the media keys, the headphone buttons and the lock screen's buttons only to the app that says it plays, and those have to control the other Device. So the display is needed, and the name says where the sound is. This app makes no sound meanwhile, and iOS can still give the display to another app that does.
- The question on Play is a system alert. If no window can show it, it isn't asked, and playback moves here.
- `PlayEntry` that arrives from another Device (Play on Pixel) is recorded here as a pick, like any other Play.
- An interruption, a route change and sleep pause the player. After a call or a wake, the app sends `WantsToResume` and waits for `Start`. It doesn't if someone pressed Pause meanwhile, the headphones were pulled out, or playback moved away. Headphones that are pulled out while it waits for `Start`, or a new call, end that wait and a move with `OutputLost`. iOS doesn't always say that a call or another app's sound ended, so one that never ended counts no more once playback goes on by hand, or another begins while it is silent here.
- While controlling, the Play and Pause buttons and the system's display show what was pressed until the other Device has done it, or didn't answer.
- When a pick can't be recorded after its `Start`, for example because the Entry is gone, the app says `StartFailed`, or that the Episode from before still plays.
- For a change of server, `stop()` runs away from the main thread. The app carries out no effect after it, also none that it already has.
- **An older server that was updated** is noticed at the first sync after launch, once an hour, and at once when the State brings shared Play choices. A choice in Settings asks the server right away. If it can't be reached, the choice waits, and it is recorded as one for all Devices when the server turns out to share them. So another Device's doesn't replace it.
- When the network comes back or a sync succeeds, the app says `OnScreen` again. That ends the library's growing wait between attempts, so the Device is back within seconds. It does so only while it is on screen.
- The Mac is on screen from launch until it quits. iPhone and iPad are on screen while any window is seen, and stay connected while they play in the background.
- All Apple apps register as the kind `desktop`. The wire has no kind for a phone or a tablet, so the other Devices choose the symbol from the name, which has “iPhone” or “iPad” in it unless the owner changed it.

Not proven on a simulator: how long iOS keeps a paused app reachable, a certificate of one's own on real hardware, real calls, headphones and CarPlay.

## Playback settings

Most are already shared.

| Setting | Before | Agreed |
| --- | --- | --- |
| Speed, Skip intro, Skip outro, Volume boost | Shared | Shared |
| Normalize volume, Enhance speech, Trim silence, Mono audio | Shared | Shared |
| Every Podcast's own overrides | Shared | Shared |
| Play puts an Episode | Each Device | **Shared** |
| Playing from a Playlist | Each Device | **Shared** |
| Resume with context | Each Device | **Shared** |
| Load next Episode early | Each Device | Each Device: it depends on the connection and data plan |
| Download Rules, Wi-Fi only | Each Device | Each Device |
| Speed picked in the player | Android: saved for all podcasts. Elsewhere: this Episode only | **The same everywhere** |

When settings become shared, a choice someone changed from the default wins over one never touched. If two Devices were changed differently, the first to update wins and the other says what changed.

## Decisions (owner, 26 Dec 2026)

1. Pressing Play here while another Device plays asks: Move here, or Control.
2. When two Devices turn out to be playing after one was offline, the latest press of Play wins. The other place is offered as a jump.
3. Play puts an Episode, Playing from a Playlist and Resume with context are shared.
4. A speed picked in the player is saved for all podcasts, with this podcast as the second choice, on every client.

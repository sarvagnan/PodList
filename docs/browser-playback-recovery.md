# How the web player recovers lost audio

The web client and the Electron app play through one `<audio>` element
(`packages/web/src/platform/Player.ts`). The browser owns its requests, buffer and retries.
This page says what the player adds, and what each engine does without it.

## What browsers do by themselves

Measured in December 2026 with local audio in Playwright's Chromium 158, Firefox 159 and
WebKit 27.2, by cutting a 60 s MP3 off after six seconds.

| | Connection lost, host fine | Host unreachable | Connection open but silent |
| --- | --- | --- | --- |
| Chromium | Asks again until it works | Asks again for about 30 s, then a network error | Waits forever |
| Firefox | Asks again for about 2 s | Then waits, also once the host is back. An error can come much later | Waits forever |
| WebKit | Says `ended`, and shortens `duration` to match | The same | Waits forever |

WebKit's answer would mark the Episode Played and start the next one.

## What the player does

- **Audio stops arriving for 10 s**: it asks again where it was, from the other source if there
  is one (host, then PodList server). Slow audio that still arrives is left alone.
- **Still nothing**: it tries each source in turn, 2 s after a refusal, for 30 s in all. Then
  playback fails once with "Try again", which resumes in the same place.
- **An end more than 5 s before the known duration**: it asks for the rest once. A second end in
  the same place is believed, because a file can be shorter than its header says.
- **Lost while paused**: nothing is shown. The next Play asks again.
- **The same element** plays every source, unless Web Audio was attached to it.

## Which shared decisions apply

| Decision | Used | Why |
| --- | --- | --- |
| Positions, listening, Played, sleep, stale events | Yes | The transport reports what it hears |
| `Retry` | No | An element hides the status, `Retry-After` and which request failed. The transport retries itself, which the contract allows, within the same 30 s |
| Prefetch | No | The hosted client stores nothing, and an element can't take over a prefetched body from another origin. Only Chromium tells whether a connection is metered |

## Limits

- WebKit lets only the element that the listener started play by itself later. Web Audio can't be
  detached, so with effects on a new element is needed, and WebKit can refuse it after a few
  seconds of silence. Playback then stops with "Try again".
- A host that cuts every connection at the same byte looks like a short file in WebKit. If the
  PodList server gets no further either, the Episode ends there.
- Playwright's WebKit is not Safari, and nothing here ran on iOS or in a background tab.
- PodList doesn't open in a private Safari window (pod-3vo7), so the WebKit tests use a temporary
  profile on disk.

## Running the tests

```bash
pnpm --filter @podlist/web exec playwright install firefox webkit   # once
pnpm --filter @podlist/web e2e:recovery                             # or --project webkit
cd packages/desktop && pnpm test:app playback-recovery
```

The scenarios are shared (`packages/web/e2e/support/recoveryScenarios.ts`). They use a local
host, a temporary PodList server and a new profile each. CI runs only the Chromium suite, without
these.

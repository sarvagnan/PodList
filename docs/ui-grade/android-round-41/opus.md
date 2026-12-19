# PodList Android, round 41: independent grade (Opus)

## Calibration (scored before any PodList evidence)

| Image | Typography | Hierarchy | Spacing & density | Color & contrast | Iconography | Consistency & polish | Clarity |
|---|---|---|---|---|---|---|---|
| Things `02-project-headings.png` | 8.8 | 8.7 | 8.6 | 8.0 | 8.3 | 8.4 | 8.5 |
| BBEdit `30-settings-menus-and-shortcuts.png` | 7.0 | 6.4 | 6.6 | 6.4 | 5.6 | 6.5 | 7.2 |

The 7 Things scores average 8.47 and the 7 BBEdit scores average 6.53.

**Exposure disclosure.**
- **Seen.** While reading the guideline sources I saw the calibration means in `examples/grades/README.md`. Earlier Opus graders scored Things at about 8.1–9.0 and BBEdit at about 6.1–7.3. I also saw the Android platform-fit reference grades in `examples/grades/platform-fit/android.md`, which are looks-only: Niagara 8.1, BuzzKill 7.3, Google Calendar 8.1 on tablet and 8.0 on fold, and Solid Explorer 7.5.
- **Not seen.** I saw no PodList grade from this round or any earlier one. I read no other review, issue or history.
- **Startup memory.** The automatic startup memory (the bd-prime hook) appeared in context, and I ignored it. Its visible preview held only build and emulator notes, with no scores.

**Sources.**
- `~/Documents/UI_Guidelines` at `0c0e8dd`: AGENTS.md, README.md, CRITIQUE.md, rubric.md, core-checklist.md, platform-fit.md (era, scoring, and the Android phone, tablet and foldable sections), color.md (opening), research/android-platform.md, research/ui-implementation.md, research/cross-platform-ui-construction.md, and examples/gallery/android.md.
- App source from `podlist-grading/android-41/frozen/`, read only.

---

## 1. Frame

| Item | Value |
|---|---|
| Task | Choose and queue podcast Episodes into Playlists, then listen. The secondary tasks are Views (saved filters), Library and subscriptions, and settings. |
| Targets | Android phone (1080×2400, 420 dpi, 411×914 dp), tablet (2560×1600, 320 dpi, 1280×800 dp) and book foldable (inner 2076×2152, 390 dpi, 852×883 dp; cover 1080×2424, 443×994 dp). API 36 emulator for behaviour and API 37 APKsim for visuals. |
| Era | Android 16, Material 3. Material Expressive is not required. |
| Posture | Calm, mid-density media library. Lists use 48 dp+ rows, and the player is artwork-led. |
| Audience | People with many subscriptions who organise listening by hand: power users who also use touch. |
| Nearest exemplar | Google Podcasts/YouTube Music for player conventions, and Google Calendar and Gmail for adaptive panes. |
| Character | Restrained PodList-blue Material 3. Domain nouns are capitalised (Playlist, Entry, Episode, View). Generated initials tiles stand in for missing art. Every edit is undoable. |
| Owner decisions respected | Three destinations (Views, Playlists, Library). The "View" term. PodList blue. Artwork-led players with no visible podcast or Episode names. The effects of these choices are scored, not the choices themselves. |

## 2. Flows

**Evidence set.** The visual evidence is `podlist-grading/android-41/` with 932 inventory rows: phone 310, tablet 303 and fold 319.
- `comparison.tsv` puts every APKsim anchor within 0.41 dp of the emulator anchor, so APKsim visuals are valid for all three targets and no emulator fallback was needed for visuals.
- The phone, tablet and fold `tests.txt` each report `OK (9 tests)`: UiStabilityTest ×8 and SheetFeedbackTest ×1.

**Tasks run (as captured), per target:**
- F1 Playlists → queue → row actions → transport.
- F2 Library → podcast → Episode → Add to a Playlist sheet → directory.
- F3 Views → View → return.
- F4 player: expand, Sleep, Entries, Switch Playlist.
- F5 search "quiet" → result → Save as a View.
- F6 New Playlist draft across rotation.
- F7 selection and Ctrl+A.
- F8 Entries, History and Timeline tabs.
- F9 draft across real process death.
- F10 feedback: duplicate name, Enter, Ctrl+Z / Ctrl+Shift+Z, Tab order, help.
- Settings, trim, reveal and audio passes; fallback (503 sync error, Ctrl+P, Ctrl+F, Play next, Switch and play); window and posture probes; toolbar supplement.

**Widths and appearances:**
- Phone: portrait and landscape.
- Tablet: landscape 1280 dp, portrait 800 dp, and a freeform window of 388×690 dp.
- Fold: inner book, tabletop and flat, plus the cover display.
- Each target in light, dark and 200% text. Contrast was requested on the phone.

**Timing.** Not observed. RESP-01, RESP-02 and FOOT-02 are N/O on the emulator.

**Images inspected: about 165 distinct PNGs**, most in labelled montages, plus full-resolution crops for the measurements. Named sets:
- Calibration: the 2 images above.
- Phone:
  - `sim/phone/{light,dark}`: 00-start, 10-playlists, 11-queue, 12-actions, 15-expanded, 16-sleep, 18-entries, 20-mini, 30-library, 31-podcast, 32-episode, 36-add, 40-views, 41-view, 50-settings.
  - `phone/behaviour` 02–04 and 09–10.
  - `phone/large` (player, sheets, rows, Episode page, menus).
  - `phone/editing` 10–15 and 22–26.
  - `phone/feedback` 01–17.
  - `phone/fallback` 2b, 3–12.
  - `phone/probes` 02–03, 09, 20a–22.
- Tablet:
  - `sim/tablet/light` 00, 10, 11, 12, 15, 16, 18, 20, 30, 31, 32, 36, 38, 40, 41, 50.
  - `sim/tablet/dark` 00, 15, 31, 50.
  - `tablet/behaviour` 02, 03, 06, 07, 09, 10, 11-hover, 11-right.
  - `tablet/large` 02, 03, 12, 22.
  - `tablet/probes` 10, 11-window-request, 12-full.
  - `tablet/editing` 11, 12, 23, 25.
  - `tablet/feedback` 01, 04, 09, 16.
  - `audio/tablet` 05, 07, 08.
- Fold:
  - `sim/fold/light` 00, 11, 15, 18, 31, 32, 36, 50.
  - `fold/behaviour` 03-0…03-3 and 07-0…07-3.
  - `fold/probes` 01b, 05a, 05b, 11, 11a, 11b, 12, 13, 15, 16.
  - `fallback/fold` 2b, 11, 14, 16.

**Checked from trees and logs only, with no image opened:**
- The settings, trim, reveal and audio passes on every target. Exception: the 3 tablet audio frames, which I did view.
- The lifecycle passes.
- Fold editing, feedback and large.
- The tablet and fold fallback beyond the frames listed above.
- The toolbar supplement (`supplement/*/toolbar.log`).

**Measurements.** I used `magick` histograms for WCAG ratios and UI Automator bounds converted to dp.

*Phone light:*

| Element | Colours | Ratio |
|---|---|---|
| Secondary text | #46464F on #FAF8FF | 8.86:1 |
| Nav label | | 8.06:1 |
| Progress track (non-text) | #777680 | 4.25:1 |
| Play button | | 6.81:1 |
| Play next (tonal) | | 13.24:1 |
| Error text | #BA1A1A | 6.13:1 |
| Snackbar | | 11.6:1 |
| Snackbar Undo | | 7.71:1 |
| Initials tiles MH / DF / SB | | 5.94 / 6.81 / 6.48 |
| No-cover fallback tiles | | 7.54 to 7.86 |

*Phone and tablet dark:*

| Element | Colours | Ratio |
|---|---|---|
| Secondary text | #C7C5D0 on #121318 | 10.89:1 |
| Primary text | #E4E1E9 | 14.35:1 |
| Link | #B8C4FF | 10.93:1 |
| Play button | | 7.70:1 |
| Play next | | 7.20:1 |
| Progress track | #918F9A | 5.83:1 |

*Target sizes.* Real controls are 48×48 dp. Smaller nodes appear only where a row is clipped at a scroll or IME edge, for example tablet `behaviour/06-podcast.xml` "Play now" 48×36 dp at y=1321–1392, which is the mini-player edge. The sheet drag handle is 32×48 dp (Material default). The Switch-and-play menu items are 121×53 dp (`fallback/fold/11-switch.xml`).

*Hinge (fold, centre at x/y ≈ 1038 px).*
- Book `behaviour/07-0-book.xml`: the list pane content ends at x=1004 and the detail starts at x=1136.
- Tabletop `behaviour/07-1-tabletop.xml`: the list ends at y=985 and the detail header starts at y=1052.
- Tabletop player `03-1-tabletop`: the artwork is above the fold and the seek bar and transport are below it. Source: `PlayerPresentation.kt:444–479`, `AdaptiveFrame.kt:78–86, 192–220`.

*Sheet widths, tablet.* Add to a Playlist is about 638 dp, centred on the detail pane (`36-add`). Sleep is 480 dp and flush with the right screen edge, with 0 dp end inset (`16-sleep`, crop x 1600–2560 px).

*Continuity.*
- Tablet rotation: 0:25 → 0:32 (`behaviour/02→03`).
- Fold postures: 0:36 → 1:00 → 1:12 → 1:29 (`03-0…03-3`).
- Process death: PID 12569 → none → 12831 on tablet and 14419 → none → 14631 on fold. The draft "Outdoors" was restored on both.

**Flow failures: none found.** Core elements hold still through every flow I inspected. The mini player, rail or nav, and the toolbar positions match across steps. Follow-ups (snackbar with Undo, inline field error, sheet actions) are fully in view at every width, including the 388 dp freeform window and the cover display.

## 3. Cross-screen inventory

| Kind | Pattern | Seen on | Mismatch |
|---|---|---|---|
| Success | Bottom snackbar above the mini player, with Undo or Redo, plus a persistent toolbar Undo/Redo icon whose label names the step ("Undo: Restore Mono audio to Off") | feedback 03–05, settings, trim, reveal and fallback 8 on all targets | none |
| Field error | Red outline and red helper under the field; primary action disabled | `*/feedback/01-duplicate` | none |
| System error | Snackbar "The server couldn't sync. Showing local data." with Try again | `*/fallback/2b-error` | none |
| Empty state | One sentence and a tonal button ("Find Episodes", "Add podcasts", "Find something to play") | feedback 04 and 09, probes 21, audio 05 | none |
| Main action | Trailing filled button in a bottom action area: Create Playlist, Start timer, Play last | editing 23, sim 16 and 36 | none |
| Destructive | Undoable menu items or toolbar actions, no alerts: Remove from this Playlist, Move to Trash | 12-actions, feedback 04 | none |
| Selection | 4 dp leading blue bar and tint: list-pane selection and Current Entry | sim 11, 31, 41, 18 | **Preview state**: tablet `sim/tablet/light/10-playlists` shows "Preview of "Default"" with the Default row not highlighted. `11-queue` highlights it once opened. |
| Focus | Visible outline on keyboard focus, with a tooltip on icon buttons | behaviour 09–10, feedback 09–13 | **Two focus styles**: a blue rounded rectangle on the rail, tabs and toolbar buttons versus a dark pill outline on some rows and buttons (phone `feedback/09-tab`, `10-next`) |
| Section heading | Title-small bold noun: "Playback settings", "This device", "Help", "Your listening" | sim 50, feedback 16, audio 07 | **"Audio effects unavailable"** names a state, not the section (sim 50 on all targets, server profile only) |
| Disabled rows | Greyed row with "Off · Server update required" | sim 50 | Repeated on every row under a heading that already says it |
| Player identity | Artwork tile and "n/4" (mini); artwork, "Episode · Nov 5 · 37:20" and "Entries · 3 next" (expanded). The Episode name is visible only in Entries ("Current Entry"). | sim 15, 18 and 20 on all targets | Deliberate. See finding 1 for its cost. |
| Sheets | Modal bottom sheet with handle, title and subtitle. On wide windows it is anchored to the pane it came from, max 640 dp. | sim 16 and 36, large 03 | Sleep (tablet) sits flush with the screen edge, while Add to a Playlist is centred in its pane |
| View subtitle | "Length at most 30 min · Shortest first" (server) versus "Unplayed · Length at most 30 min · Shortest first" (local profile, audio pass) | sim 40 vs audio 01 | Probably fixture data. Marked as an evidence gap, not a defect. |

## 4. Checklist (core, 81 IDs)

Verdicts are for the phone. Tablet and fold differences are listed after the table.

| Group | Pass | Fail | N/O | N/A |
|---|---|---|---|---|
| Flow stability | FLOW-01, 02, 04, 06, 07 | – | FLOW-03 | FLOW-05 (no peer panes on phone) |
| Keyboard | KEY-01, 04, 08 | – | KEY-06, 07 | – |
| Alerts, sheets, popovers | DLG-01, 05, 07, 09 | – | DLG-02, 03, 04 (no alert seen) | – |
| Controls | CTRL-03, 04, 05, 06, 07 | – | CTRL-08 | CTRL-02 |
| Lists | LIST-02, 06 | – | LIST-07 | LIST-01, 03, 04, 05 |
| Data safety | DATA-01, 04, 05, 06 | – | – | – |
| Drag & drop | DRAG-01 (Move up/down equivalents) | – | DRAG-03, 05, 06 | – |
| Pointer | PTR-04 (tooltips on focus) | – | PTR-03 | – |
| Appearance | APPEAR-03, 04, 09, 10, 11 | – | APPEAR-05 | – |
| Typography | TYPE-02, 03, 05, 06, 07, 08 | – | – | – |
| Writing | COPY-01, 02, 03, 04 | – | – | COPY-05 |
| Accessibility | AX-01 (tree; live TalkBack N/O), 02, 04, 05 | – | – | – |
| Launch & help | START-01, 02, 03, 06 | – | START-04, 05 | START-07 |
| Edit | EDIT-02 (Ctrl+A, field editing) | – | EDIT-05 | – |
| Windows, toolbars, panes, settings | WIN-03, TOOL-06, SET-01 | – | – | SIDE-03, SIDE-04 (no panes on phone) |
| Responsiveness | – | – | RESP-01, RESP-02, FOOT-02 | – |

**Evidence for the passes that set scores:**
- **DATA-01.** The draft survives rotation (`phone/editing/24-f6-03-rotated`) and real process death (`*/lifecycle/03-f9-03-reopen`, with the PIDs above).
- **DATA-04.** Ctrl+Z and Ctrl+Shift+Z work across steps, and the toolbar labels chain correctly (`*/feedback/04–05`, `supplement/*/toolbar.log`).
- **DATA-05.** Undo scrolls Trim silence back to the top and restores its value on all three targets (`trim/*/05-undo.xml`, `reveal/*/02-undo.xml`).
- **COPY-02.** The sync error says what happened and offers Try again.
- **KEY-08.** Settings › Help › Keyboard shortcuts lists them (`*/feedback/17-shortcuts`). Space is not listed (see finding 6).
- **APPEAR-03.** The contrast request changed no pixels except the clock (3,662 px). The base already exceeds 7:1 for text, so this passes.
- **WIN-03.** Phone landscape, the tablet freeform window at 388 dp, and the fold cover all lay out without clipping.
- **DLG-09.** Menus open from the kebab or Switch Playlist button that triggered them, and the context menu opens at the pointer.

**Tablet differences from phone:**
- FLOW-05 → Pass. The list and detail titles share y=51 (`sim/tablet/light/00-start`).
- SIDE-03 → Pass. In portrait (800 dp, single pane) and in the 388 dp freeform window, Back and the rail return to the list.
- SIDE-04 → Pass. Selection is highlighted in every opened state, with the preview-state note from the inventory.
- PTR-03 → Pass. Right-click opens a context menu at the pointer (`behaviour/11-right`) and hover highlights the row (`11-hover`). Pointer shape is still N/O.

**Fold differences from phone:** the same as tablet. Hover and right-click are in `fold/behaviour/11-hover` and `11-right`.

**Totals:**

| Device | Pass | Fail | N/O | N/A | Coverage |
|---|---|---|---|---|---|
| Phone | 52 | 0 | 19 | 10 | 52/71 = **73.2%** |
| Tablet | 56 | 0 | 18 | 7 | 56/74 = **75.7%** |
| Fold | 56 | 0 | 18 | 7 | 56/74 = **75.7%** |

**No failures, so no caps apply.** The brief's required N/Os are all reflected: physical hinge, live TalkBack, physical performance, timed typing, release footprint, and RESP-01, RESP-02 and FOOT-02.

### Android platform-fit signals

| Signal | Phone | Tablet | Fold | Evidence |
|---|---|---|---|---|
| L1 Navigation | Native | Native (rail) | Native (rail inside, bottom bar on cover) | 3-item bottom bar. Top app bar with Up on inner screens, none at the roots. A rail at ≥600 dp, and the bottom bar returns in the 388 dp freeform window and on the cover. |
| L2 Visual language | Native | Native | Native | Consistent Material 3 components, icons and type scale |
| L3 Density, text, frame | Native | Native | Native | 48 dp targets. Clean 200% reflow. Edge to edge. Action bar above the IME (`editing/23`). |
| L4 Uses the window | – | Native | Native | Rail and list-detail for Views, Playlists and Library. Pane-anchored sheets, max 640 dp. Fields capped at the pane width. **Exception:** the player hides context despite having room (finding 1). |
| L5 Fold-aware layout | – | – | Native (R, emulator hinge) | Content clears the fold in book and tabletop, and the tabletop player splits at the hinge. The physical hinge is N/O. |
| B1 System Back | Native | Native | Native | Back hides the IME, then leaves. It follows the task history. Predictive-back animation N/O. |
| B2 Preferences & access | Native | Native | Native | Tree names on every real control. Text scales. Appearance offers System default, Light and Dark. The contrast preference is ignored, but the base is already high. Language N/O. |
| B3 Surfaces & lifecycle | Native (partial) | Native (partial) | Native (partial) | State restored after process death. A Share button exists; the Sharesheet, notifications and media session are N/O. |
| B4 Input parity | – | Native | Native | Visible focus, tooltips, Ctrl shortcuts, right-click and hover |
| B5 Windowing | – | Native | Native | Freeform 388×690 dp keeps Default open, and full screen restores list-detail (`tablet/probes/11→12`). Caption bar N/O. |
| B6 Connected displays | – | N/O | N/O | not tested |
| B7 Fold continuity | – | – | Native | Playback, selected Playlist, podcast and Entries carry across book → tabletop → closed → flat and close → reopen (`behaviour/03-*`, `07-*`, `probes/11→12`, `fallback/fold/14→16`) |
| B8 Cover & inner | – | – | Native | The cover gets a true compact layout with bottom nav, works at 200% and in dark, and keeps the search query (`probes/11–16`) |

## 5. Scores

Posture: calm media library. Stability is the same in light and dark, so one number is given.

### Phone

| Category | Score | Evidence | Principle |
|---|---|---|---|
| Typography | **8.2** | The Roboto M3 scale is used consistently: 22 sp titles, 16 sp row titles, 14/12 sp metadata. The 200% text reflows (row actions drop below the text, Episode actions form a 2×2 grid) with no clipping. Below Things: the "Current Entry · Deep Field" kicker in label-small and the 11–12 sp time labels are small beside the large initials. | legibility, hierarchy by weight |
| Hierarchy | **7.9** | Lists and detail pages lead correctly: title, then metadata, then actions. In the player the generated "DF" initials are the loudest element on screen, while what is playing has no visible label. That is owner choice, and its cost is scored here. | most important first |
| Spacing & density | **8.1** | A 16 dp gutter and 48–72 dp rows throughout. Sheets breathe. Row action pairs are evenly spaced. | rhythm, consistent spacing |
| Color & contrast | **8.4** | All measured pairs pass with margin in both appearances (8.9–14.4:1 text, 4.25–5.8:1 tracks). Restrained PodList blue. Dark is a true M3 scheme. The lone green subscribed check sits outside the palette. | contrast, restraint |
| Iconography | **7.8** | Material Symbols at one weight. The ±15/30 glyphs are standard. The generic document glyph for the "Episode" link and the toolbar's Undo/Redo slot are fine. The mini player's 15/30 glyphs render small and thin next to the 48 dp play button. | familiar symbols, consistent scale |
| Consistency & polish | **8.0 (stability 8.6)** | One success, error and empty pattern app-wide. The labels in Undo history are exact. Held back by the two focus styles, the state-as-heading, and the preview-state highlight. Stability: core elements hold still, with no flow failures. | one pattern per kind |
| Clarity | **7.6** | The domain vocabulary is consistent and precise ("Play next / Play last", "Already in this Playlist. Moving the Entry keeps your progress."). Held back by three things: (a) neither player shows which Episode is playing, so sighted users must open Entries; (b) "n/4" alone in the mini player; (c) "Audio effects unavailable" as a heading with each row repeating "Server update required". | visibility of status, plain language |
| Platform fit | **8.5** | Looks 8.6 and Behaves 8.4, so (8.6 + 2×8.4)/3 = 8.47. All L and B signals are Native. Behaves is held below 9 by the unobserved Sharesheet, media notification and predictive back, and by the ignored contrast preference. | belongs on Android |
| Interaction & feedback | **8.6** | Every edit is undoable from the snackbar, Ctrl+Z or the toolbar, with labelled steps. Undo reveals offscreen results. Drafts survive process death. Ctrl+F, Ctrl+P and Ctrl+A work. The 503 recovers with Try again. Below 9: Space is undocumented, Ctrl+P is overloaded, and timing is unobserved. | forgiveness, feedback |
| **Overall** | **8.2** | It serves the queue-and-listen task very well and feels native. The weakness holding it down is Clarity: the artwork-led player hides what's playing. The lowest category is 7.6, so the cap would be 9.6, which does not bind. No checklist caps apply. | serves task, at home |

### Tablet

| Category | Score | Change from phone and reason |
|---|---|---|
| Typography | **8.2** | Same scale. Large text at 1280 dp holds hierarchy (`large/12`, `22`). |
| Hierarchy | **8.0** | +0.1. List-detail keeps context beside content. Selection is highlighted. |
| Spacing & density | **7.9** | −0.2. The expanded player leaves the lower ~120 dp and the controls' side area empty (`sim/tablet/light/15-expanded`). The mini-player bar spans about 1,100 dp with all controls in a 240 dp cluster. The Sleep sheet sits flush with the right screen edge with 0 dp inset. |
| Color & contrast | **8.4** | Same tokens and the same measurements in light and dark (`sim/tablet/dark/00`, `15`, `31`, `50`). |
| Iconography | **7.8** | Same set. The rail icons are clear. |
| Consistency & polish | **8.1 (stability 8.6)** | +0.1. Pane-anchored sheets and snackbars are consistent. The preview-state highlight mismatch is most visible here. |
| Clarity | **7.6** | Same. The cost of the hidden name is greater with this much room: "DF 1/4" in a full-width bar. |
| Platform fit | **8.6** | Looks 8.7 and Behaves 8.6, so (8.7 + 17.2)/3 = 8.63. L4 and B4–B5 are Native and B6 is N/O. |
| Interaction & feedback | **8.8** | +0.2. Hover, right-click context menu at the pointer, visible focus with tooltips. The freeform resize keeps the open Playlist. Rotation keeps playback and selection. |
| **Overall** | **8.3** | The best of the three layouts for managing a library. Limited by Clarity (7.6) and the under-used player space. No caps. |

### Fold (inner, cover and postures judged separately)

| Category | Score | Change from phone and reason |
|---|---|---|
| Typography | **8.2** | The cover at 200% (`probes/11b`) and inner large text hold up. |
| Hierarchy | **8.0** | +0.1. The inner list-detail matches the tablet. The tabletop library puts the list above the fold and the detail below. |
| Spacing & density | **8.0** | −0.1. The 852 dp inner width suits the two-column player better than the tablet does (`sim/fold/light/15-expanded`). Tabletop scroll shows a 2 dp clipped progress line under the sticky detail header (`probes/05b-tabletop-scrolled`). |
| Color & contrast | **8.4** | The cover in dark matches the phone (`probes/11a`). |
| Iconography | **7.8** | Same. |
| Consistency & polish | **8.1 (stability 8.5)** | The posture changes keep the core elements in their pose-appropriate places. Final states only; transition frames are N/O. |
| Clarity | **7.6** | Same as phone. |
| Platform fit | **8.7** | Looks 8.7 and Behaves 8.7. L5, B7 and B8 are Native on the emulator. The physical hinge is N/O. |
| Interaction & feedback | **8.8** | Continuity on fold, unfold, tabletop and flip is complete. Fallback collapse and reopen restore Entries for the switched Playlist (`fallback/fold/14→16`). |
| **Overall** | **8.3** | The book, tabletop and cover layouts are each deliberate and correct. Limited by Clarity. No caps. |

*Per layout:*
- **Cover:** a phone-grade compact layout that keeps the open Playlist and the search query.
- **Book:** the hinge is the pane and column boundary.
- **Tabletop:** the player puts the artwork above the fold and the transport below; the library puts the list above and the detail below.
- **Flat:** returns to list-detail with the selection kept.

## 6. Findings, most severe first

There are no blocker or major checklist failures. Everything below is minor, a design preference, or an evidence gap.

1. **Players don't show what is playing.** All targets, design cost of an owner choice.
   - Evidence: `sim/phone/light/15-expanded.png`, `sim/tablet/light/00-start.png` (mini player "MH 2/4"), `sim/tablet/light/15-expanded.png`.
   - Problem: the Episode and podcast name is reachable only by TalkBack ("Now Playing: Deep Field · The quiet edge…") or by opening Entries. The generated "DF" initials tile is the only visual identifier, and it does not tell apart Episodes of the same podcast. On a 1280 dp tablet the mini player has about 850 dp of empty bar.
   - Principle: visibility of system status (Clarity, Hierarchy). This is not a checklist fail, because AX-01 passes and the choice is the owner's. It costs sighted low-vision and cognitive-load users the most.
   - Smallest fix that keeps the artwork-led design: put the Episode title in the existing "Episode · Nov 5 · 37:20" link (for example "The quiet edge of… · Nov 5"). On widths ≥600 dp, show one title line in the mini player.
2. **Two keyboard-focus styles.** Phone, tablet and fold.
   - Evidence: `phone/feedback/09-tab.png` vs `10-next.png`; `tablet/behaviour/09-tab.png` (blue rectangle).
   - Problem: rail, tab and toolbar focus is a blue rounded rectangle, while some rows and buttons show a dark pill outline.
   - Check: KEY-04 still passes. The issue is consistency and polish.
   - Likely cause: the default Material indication mixed with a custom `focusBorder` modifier.
   - Fix: one focus modifier everywhere.
3. **"Audio effects unavailable" heading.** All targets, server profile.
   - Evidence: `sim/*/light/50-settings.png`.
   - Problem: the section is titled by its state, and each of the 4 rows repeats "Off · Server update required".
   - Principle: plain language. COPY-01 passes.
   - Fix: title it "Audio effects". Use one supporting line, "Needs a PodList server update to change", and show the rows as "Off".
4. **Tablet Sleep sheet is flush with the screen edge.**
   - Evidence: `sim/tablet/light/16-sleep.png`. The 480 dp sheet spans x 1600–2560 px, so its end inset is 0 dp.
   - Cause: `FeedbackSheet` anchors to the pane it came from and caps its width at that pane (`frozen/.../SheetFeedback.kt:119–124`). The player's control column touches the window edge.
   - Fix: add a 16–24 dp end inset when the pane touches the window edge, or anchor player sheets to the whole player.
5. **No list highlight in the preview state.** Tablet and fold.
   - Evidence: `sim/tablet/light/10-playlists.png` vs `11-queue.png`.
   - Problem: the detail shows "Preview of "Default"" but no row is marked.
   - Check: SIDE-04 still passes, because nothing is selected yet.
   - Fix: a lighter "previewed" tint on the Default row, or title the pane "Active Playlist".
6. **Shortcut reference.**
   - Evidence: `*/feedback/17-shortcuts.png`.
   - Problem: Space (play/pause on media apps) is neither listed nor observed. Ctrl+P is used for play/pause, which collides with Print in desktop-mode conventions. KEY-08 passes.
   - Fix: list or add Space and the Media Play/Pause key. Keep Ctrl+P as a secondary shortcut.
7. **The system contrast preference has no effect.**
   - Evidence: `phone/feedback/06-normal` vs `07-contrast-requested` (only the clock changed).
   - APPEAR-03 passes, because the base contrast is high. Progress tracks are 4.25:1 and outlines are near 3:1.
   - Fix: map `UiModeManager.contrast` to the M3 medium and high contrast schemes.
8. **Clipped progress line under the sticky header in tabletop.**
   - Evidence: `fold/probes/05b-tabletop-scrolled.png`.
   - Problem: a 2 dp blue segment of a scrolled-off row shows under the "Deep Field" header.
   - Fix: clip list content to below the header, or give the header an opaque bottom edge.

**Highest-impact design opportunity per target:**
- **Phone:** a one-line Episode title in the expanded player, inside the existing link row. It removes the largest Clarity cost while keeping the art-led composition.
- **Tablet:** at ≥840 dp, open Now Playing with the Entries pane already beside it, as `18-entries` already does, and let the mini player carry the title. That uses the empty space and shows what's playing and what's next at a glance.
- **Fold:** the same as tablet for the inner display. In tabletop, also show the title and Entries count in the upper half beside the artwork, so the upper screen identifies what's playing while the hands use the lower half.

## 7. Evidence gaps

- **Required N/O:** physical hinge, live TalkBack, physical performance and timings (RESP-01, RESP-02, FOOT-02), timed typing, release footprint, connected displays (B6), predictive-back animation, the Sharesheet, and media notifications.
- **Tree-only checks:** about 30 frame sets were checked from trees and logs only (see Flows). The trim and reveal results rest on the UI Automator checked states and snackbar text.
- **Clipped nodes:** a few unnamed actionable nodes appear in trees, such as `fold/editing/10-f5-01-search.xml`, a 419×48 dp row under the IME. Each is a row clipped at a scroll or IME edge, where UI Automator drops the offscreen children. I recorded these as capture artefacts, not AX-01 misses. Live TalkBack would settle it.
- **Duration mismatch:** the fixture has one 37:20 MP3, so player durations differ from the feed metadata (29:08 vs 37:20). This is a fixture artefact.
- **Local vs server subtitle:** "Under 30 minutes" has an extra "Unplayed" term in the local profile (`audio/*/01`). It is probably data-driven, but this was not confirmed.
- **Audio effects:** they were disabled in the server-profile visuals because the replay server advertises protocol 11 and the app requires 12 (`frozen/.../SyncProtocol.kt`). Their enabled visuals were seen only in the local-profile audio pass.

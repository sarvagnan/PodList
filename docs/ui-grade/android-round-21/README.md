# Android round 21 · hybrid capture pilot

14 December 2026 · `pod-apx.34` · [Capture and verification commands](../../../scripts/android-ui/README.md)

**Use APKsim for settled app content and the Android emulator for platform behaviour.**
The pilot compares two runtimes on a single unchanged build. It supplies capture
evidence for the next review. It assigns no new UI scores.

## Evidence and decisions

One small Boat VM ran three independent API 37 APKsim instances concurrently.
Each had its own replay server with the same fictional seed. The prebuilt APK,
fixture script and seven seed files matched the inputs for the [API 36 emulator
controls](../android-round-20/BRIEF.md). The unchanged debug APK's SHA-256 was
`75ed0a4746e597b8d23418fa01fdd0eebd9ba608843a99aec540005ef5d30da0`.
The original 409 emulator pairs remain frozen. No emulator capture was repeated
on this build. For a changed build, capture **both** sides again.

| Target | Matched flat display | New APKsim pairs | Emulator platform pairs | Paired references | Largest edge difference |
| --- | --- | ---: | ---: | ---: | ---: |
| Phone | 1080 × 2400, 420 dpi | 59 | 79 | 12 | 0.38 dp |
| Tablet | 2560 × 1600, 320 dpi | 59 | 80 | 12 | 0 dp |
| Unfolded | 2076 × 2152, 390 dpi | 59 | 86 | 12 | 0.41 dp |

Each visual tour has three setup frames, 28 light frames and 28 dark frames.
The 36 reference screens are a subset of those tours with matching emulator
controls. Of 93 named controls compared, 53 matched exactly and 40 differed by
one physical pixel. All were inside the 2 dp pilot tolerance. The comparison
measures rectangle edges. The system overlays and transient state still differed.

The local index is `podlist-grading/android-21/inventory.tsv`. Each row identifies
a PNG and its JSON or XML tree. `comparison.tsv` records the reference paths,
labels and rectangles. The APKsim `sim/SHA256SUMS` manifest has SHA-256
`9113ce5498154549a24b3363ecf215523599edbb3b6522d2ea9ccea3a59ac911`.
The 128 additional emulator control pairs remain available to adjudicate differences.
With this split a future run would need 281 emulator pairs instead of 409, before
any fallbacks. This is a capture count estimate. The pilot did not benchmark total
cost or elapsed time against a new emulator run.

## Instructions for graders

Apply the same UI_Guidelines full audit and separate Android phone, tablet and
foldable criteria as the [joint audit](../android-round-20/BRIEF.md). Give each
grader the same index and inputs. Keep the sources identifiable in findings.

- **Visual flows** use APKsim for setup, Playlist and Entry menus, paused Now
  Playing, Sleep, Entries, Library, podcast and Episode detail, Add to a Playlist,
  Views and Settings. Judge app content at 100% text in both appearances.
- **Platform flows** use the emulator for 200% text, real system appearance changes,
  keyboards, selection, shortcuts, focus, pointer input, rotation, freeform windows,
  draft recovery and process death. Only emulator posture runs cover book, tabletop,
  cover and reopen. The simulated unfolded window is flat.
- **System edges** always use the emulator. In the APKsim start screens the bottom
  64 px on tablet and 78 px on the unfolded display are a solid synthetic bar.
  This masks part of the mini player even though the underlying Play coordinates
  match. Use the emulator's `light/00-start` for gesture clearance and the real
  navigation treatment. The emulator gesture overlap reported in round 20 still
  needs a fix.
- **State differences** matter. APKsim changes appearance in the app, leaving an
  Undo action, and pauses playback before player stills. The original emulator
  run used the OS theme switch and a different elapsed playback position. Ignore
  differences in clock text, seek position and the appearance Undo action when
  comparing geometry. Use emulator flows to judge the system toggle or playback
  behaviour. The first dark Settings attempt restored a scrolled position. The
  recorder returned to the top in the same instances and captured the final two
  steps of each tour.
- **Disagreements** go to the emulator. Keep each sequence on a single runtime.
  Never combine a before and after from different sources. Record the reason if
  a visual discrepancy requires switching a whole flow. Check accessibility
  names, roles and values against the corresponding tree. Mark unsupported
  behaviour N/O, including physical hinge usability, live TalkBack, production
  audio and performance. The demo audio was silent and simulator output disabled.

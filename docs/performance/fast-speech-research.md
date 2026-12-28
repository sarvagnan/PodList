# What helps people follow a podcast at 2.5× or 3×?

28 December 2026 · PodList · pod-mt9p, pod-ebq.27 and pod-ebq.28

**Test two changes independently.** First, change where the renderer joins the audio. Second, change how much time the player gives to words and pauses. A good join can sound smooth even when there is too little time to understand a sentence. This is a research proposal based on existing evidence. No new listening trials were run.

The [Rust prototype guide](audio-experiments.md#compare-speech-at-the-same-speed) covers the subsequent experiment with pitch-aligned joins.

## Evidence from PodList

The [desktop scaler](../../packages/audio/src/time_scale.rs) uses waveform similarity overlap-add (WSOLA). At 48 kHz it works with 40 ms windows, 20 ms overlaps and a search span of about 6.7 ms. At 3×, a typical 20 ms output step advances about 60 ms through the source. A good waveform match can still leave out the beginning of a short word. The scaler records how output frames correspond to input frames. The [shared renderer](../../packages/audio/RENDER.md) also needs those points for skips, chapters and the playback clock.

The experiments in Beads pod-ebq.27 and pod-ebq.28 compared two **experimental** revisions, 204cf311 and 79aa7755. These results do not describe a release comparison. The latter tried removing whole pitch periods while protecting short sounds.

- In the 24-clip local Whisper check at 3×, the new version changed 17 percentage points fewer words relative to the reference transcript. The reported 95% interval for the improvement was 5 to 31 points. There was no clear improvement at 2.5×. This measures a recognizer.
- In the 25 December blinded GPT-6.3-Astra comparison on five clips with repeats, 5 judgments favored the new version, 10 favored the older version and 15 were ties. On the overlapping voices and laughter sample, the older version won 5 of 6. Repeated judgments from one model cannot establish a listener preference.
- The [Apple measurements](apple-sample-buffer.md) distinguish real-time playback from offline rendering. Use live AVPlayer for the reference. The offline Apple pipeline introduced gaps the player did not have.

## Prior work and what to borrow

| Evidence | Design implication |
| --- | --- |
| [Media3 Sonic source, version 1.11.2](https://raw.githubusercontent.com/androidx/media/1.11.2/libraries/common/src/main/java/androidx/media3/common/audio/Sonic.java) estimates a pitch period and joins waveforms offset by that period. | Use Sonic as a reference above 2×. Pitch is most useful where a voice repeats cleanly. |
| [Covell, Withgott and Slaney, Mach1](https://www.ee.columbia.edu/~dpwe/papers/CovWS98-mach1.pdf) reported better comprehension for nonuniform compression in 14 listeners. The experiment used single-pitch speech and matched the overall rate per clip. | Test a varying local rate at equal total duration. Do not assume their gains transfer to a group discussion. |
| [Valentini-Botinhao and colleagues](https://arxiv.org/abs/1901.07239) found a benefit for normal speech when silence was compressed more than speech. | Test a pause budget with Trim Silence enabled. Preserve short conversational gaps. |
| [Janse](https://www.isca-archive.org/icslp_2000/janse00b_icslp.html) found no intelligibility difference between three syllable timing strategies. A [German speech-in-noise study](https://pubmed.ncbi.nlm.nih.gov/24606289/) favored its uniform algorithm. | Keep a uniform baseline, include noise, and listen for lost words as well as changes in rhythm. |

## Experiments in order

**1. Choose the join by confidence.** Compare the current scaler, both experimental revisions, a hybrid, Sonic and live AVPlayer. Give the hybrid a pitch-aligned join only after adjacent frames agree on a strong period. Require a clear advantage over competing periods. Protect sharp attacks and short unvoiced consonants from cuts. When confidence is low, retain the baseline join. Use separate thresholds for entering and leaving the pitch-based path so it does not alternate every frame. Test the overlap and laughter regression first. Keep the lookahead bounded and use a common cut across stereo channels.

**2. Share the time budget with the pause trimmer.** With the listener's permission to trim pauses, try a mode that targets the selected speed over a phrase. For 48 seconds of speech and 12 seconds of breaks, 2.5× gives 24 seconds. Uniform compression leaves 19.2 seconds for speech. Leaving 3 seconds for breaks gives speech 21 seconds, or about 2.29×. The available time will vary by passage. The [existing trimmer](../../packages/audio/src/trim.rs) and scaler must agree on the budget so pauses are only shortened once. Preserve existing speed semantics in the control arm. When there are no spare pauses, report the actual rate and never silently extend the program. Reset timing and pitch history on seek.

**3. Test understanding and fatigue.** Randomize passages across listeners and algorithms so each person hears a given passage only once for comprehension. Use different passages for repeated paired preferences. Include fast and slow speakers, high voices, accents, names, numbers, cross-talk, laughter and music beds. Match loudness and total duration. Test 2×, 2.5× and 3× separately. Begin with a pilot and use the observed variability to size a follow-up.

Score names and numbers, short factual answers and effort after a longer segment. Log audible defects, duration drift, CPU, battery, seek recovery and control latency. Report uncertainty by listener and clip. Keep the current defaults unless a change improves human comprehension or reduces effort without a meaningful loss of understanding, including on the overlap cases. Automated transcript and pitch scores are useful for triage.

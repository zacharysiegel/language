# Backlog

Known gaps, recorded when found.

## Web app

- Settings are controls in the navigation bar; the web app needs a settings page, as the iOS and Android apps have.
- Open-response grading runs only in browsers that get wllama's default build (Chromium). wllama's compatibility build (Safari) cannot read a GGUF file holding more than 4 GiB of tensor data, so it needs the split model, and its WebGPU queue times out after 30 s on a 512-token prompt batch, so it needs 128-token batches; with both it grades, but reads the prompt in about 50 s.

## Native macOS app

- Plan and build a native macOS app that grades open responses with cross-llama's llama.cpp backend (Metal), free of the browser limits: the 4 GiB WebAssembly memory of wllama's compatibility build, browser storage quotas, and a per-profile model download. It needs native model download management, which cross-llama leaves to the app.

## iOS app

- On iPhone a unit's tab row scrolls sideways, so the Practice tab starts off-screen.

## Courses

- Ukrainian has no male macOS voice: Apple offers only Lesya, so in the macOS recordings the Ukrainian male speakers use Lesya (Enhanced).
- ZONOS3-Mini cannot take stress: its pronunciation groups have no stress symbol (Zyphra drops stress marks in training), and Russian IPA written with reduced unstressed vowels did not shift stress consistently in a test. Russian and Ukrainian zonos clips therefore stress words as the model guesses. In the same test, plain text keeping its U+0301 marks moved the measured prominence the expected way in 5 of 7 measurable pairs; a listening test should decide whether zonos text keeps the marks.
- FLEURS-R labels its Spanish only as Latin American, so the Mexican Spanish course's zonos voices are not confirmed Mexican. Spanish and Ukrainian have two zonos speakers of each gender.
- The zonos recognition check passes errors Whisper's language model repairs: an inserted vowel (uk "бджола́" heard as "Боджола", under the 0.34 short-text tolerance), a wrong ending ("мяса" for "м’я́со"), a year missing "hundert" that Whisper writes as "1989". A second recognizer with no language model (wav2vec2 CTC) heard most of these in the speech engine evaluation.
- Only zonos clips are checked by speech recognition; wrong words in Kokoro and macOS `say` clips ship unseen.
- A clip that no zonos voice speaks recognizably plays another engine's recording, so a dialogue line can change engine and voice.
- `speech_language.rs` still lists the Kokoro speed variants and the macOS Eloquence voices the speech engine evaluation recommends dropping.
- Only Brazilian Portuguese taught in English has a grader prompt (`shared::grading::GraderPromptKind`), so the courses in Mexican Spanish, French, German, Russian and Ukrainian cannot have open responses.

## Hosting

- Detach `language.zach.ro` and `repository.language.zach.ro`, and remove `https://language.zach.ro` from `tools/course_builder/r2-cors.json`, once no supported app build reads them (Android version code 2 and earlier, and iOS builds before the move to `plainspoken.zach.ro`).

## History

- Commit `0dd4266 (language)` does not compile on its own: its `main.rs` references the `set-artifact-cors` command, which arrives in the next commit, `dcbb42b (language)`. Every later commit builds.

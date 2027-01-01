# NEXUS MUSIC · F0 individual

This workspace retains the H0 viability tools and implements the individual F0 slice. Rust owns the CPAL/WASAPI audio callback, sample clock, MIDI input translation, WAV writer and SQLite `.nmp` persistence. The Tauri shell exposes transport, capture, project and runtime-status commands. The UI remains a compact diagnostics/F0 surface.

## Workspace

- `crates/contracts` contains shared data contracts and the bounded SPSC queue.
- `crates/audio-engine` contains 48 kHz stereo output, 256-frame callback processing, a basic synth/metronome, and asynchronous WAV capture.
- `crates/midi-engine` connects supported MIDI inputs and anchors translated channel events to the audio sample clock.
- `crates/project-store` migrates, saves and reopens minimal SQLite `.nmp` sessions.
- `crates/evidence` writes dated evidence records with build and machine metadata.
- `crates/probe` builds `nexus-probe`.
- `src-tauri` provides the native IPC surface and H0 evidence reader.
- `typescript/contracts` contains the matching strict TypeScript definitions.
- `H0/evidence` documents the runtime evidence layout. Probe runs create dated files there.
- `docs/adr` records Sprint 0 decisions.

## Probe commands

Run from the repository root. Every probe command prints JSON to stdout and writes a dated JSON record under `H0/evidence/YYYY-MM-DD/`. Device operations need real hardware and drivers.

```powershell
cargo run -p probe -- audio list
cargo run -p probe -- audio capture --device "<device name>" --rate 48000 --seconds 600 --out take.wav
cargo run -p probe -- midi list
cargo run -p probe -- midi listen --port "<input port name>" --seconds 30 --out events.ndjson
cargo run -p probe -- latency run --device "<device name>" --rate 48000 --block 256 --impulses 1000 --runs 3 --seconds 30
cargo run -p probe -- report --dir H0/evidence
```

`audio list` enumerates available CPAL hosts and devices without opening a stream. It reports input/output channel counts, supported sample-rate ranges, the default sample rate and format, and a fixed default buffer size only when the backend exposes one. `audio capture` uses the device's default input channel count when `--channels` is omitted, writes PCM16 WAV, and records expected/captured/lost frames and stream errors. Relative `--out` paths are placed in that day's evidence folder. `midi list` reports input/output ports. `midi listen` records unparsed bytes as NDJSON with callback timestamps. Manufacturer data is null because midir does not expose a portable manufacturer field.

The latency command deliberately reports `pendiente` and exits with an error until a synchronized physical duplex loopback and cross-correlation path is implemented and validated. It never treats block size as measured round-trip latency. Short `--seconds` values are diagnostic and cannot certify the architecture's H0 acceptance run, which calls for 1,000 impulses, three 30-minute runs and 60 seconds of stabilization for each driver.

`report` summarizes the latest stored evidence per command. `project-store` exposes `open_and_migrate(path)` and runs a schema verification smoke test.

The H0 panel invokes the read-only Tauri command `read_h0_diagnostics`. The F0 section opens the MiniFuse 2 output and Input 1/2, sends Play/Pause/Stop/BPM/loop and MIDI-profile commands, and shows sample-clock and MIDI counters from the native runtime. Capture WAV data is written on a worker thread. Project paths are explicit `.nmp` SQLite files. CPU and round-trip latency remain unavailable until genuinely measured.

## F0 hardware smoke test

Run the app from the repository root. This path does not run `nexus-probe` or write under `H0/evidence`.

```powershell
npm run tauri -- dev
```

In the shell, select **Abrir MiniFuse / Audio**, confirm the active output, then press **Play** and check that the native sample counter advances. Set a MIDI profile and play each connected MPC Studio, MPK Mini 3 and Launchkey MK3. Confirm the connected-port, received-event and dropped-event counters. Enter a WAV path such as `recordings/take-01.wav`, press **Grabar toma**, speak into MiniFuse Input 1/2, then press **Detener y cerrar WAV**. Enter an `.nmp` path such as `session.nmp`, save, reopen it and confirm its track, clip and take counts.

Use headphones or a low monitor level for the metronome and MIDI test tone. The output target is MiniFuse 2 only. WAV capture uses 48 kHz stereo PCM16. A nonzero dropped-sample count or callback error marks the take with a discontinuity.

## Build and tests

```powershell
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
npm run build
```

The Tauri shell requires the Windows Rust target, WebView2 and the platform build prerequisites. F0 unit tests cover the sample clock, bounded SPSC, MIDI translation, deterministic offline rendering, WAV encoding and project round-trip. They do not certify hardware stability or latency. The H0 probe commands above intentionally write evidence and are separate from the F0 smoke test.

See `docs/NEXUS_MUSIC_Arquitectura.md` (review 1.2), `docs/CONTEXTO_EQUIPOS.md`, and the decisions in `docs/adr/`.

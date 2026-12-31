# NEXUS MUSIC · Sprint 0

This workspace implements the H0 viability accelerator. Rust owns the probe CLI, shared serializable contracts and the first SQLite `.nmp` schema. `src-tauri` is an empty native window scaffold, and `src` contains only a TypeScript placeholder. No studio engine, real-time graph, IPC, sampler, mixer, synthesizer or plugin host is included.

## Workspace

- `crates/contracts` contains data-only Rust contracts.
- `crates/project-store` creates and verifies the SQLite schema v1.0.
- `crates/evidence` writes dated evidence records with build and machine metadata.
- `crates/probe` builds `nexus-probe`.
- `src-tauri` is the empty Tauri shell.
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

The React H0 panel invokes the read-only Tauri command `read_h0_diagnostics`. It searches the workspace for `H0/evidence`, parses local JSON records on a blocking worker, and returns the latest audio/MIDI lists plus capture and latency states. The refresh action performs only this local read. It does not run `nexus-probe`, open a device, or change the selected UI mode outside the frontend state.

## Build and tests

```powershell
cargo build --workspace
cargo test --workspace
npm install
npm run typecheck
npm run tauri -- dev
```

The Tauri shell requires the Windows Rust target, WebView2 and the platform build prerequisites. H0 cannot be closed from synthetic CI evidence. Run the listed hardware probes on the target Windows machine, use a real input port for MIDI listening, and verify a physical return path before a future latency implementation is considered valid.

See `docs/NEXUS_MUSIC_Arquitectura.md` (review 1.2), `docs/CONTEXTO_EQUIPOS.md`, and the decisions in `docs/adr/`.

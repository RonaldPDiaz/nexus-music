import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

type AudioDevice = { host: string; name: string; input_channels: number; output_channels: number };
type MidiPort = { name: string; direction: string; manufacturer: string | null };
type EvidenceSummary = {
  command: string; date_utc: string; device: string | null; result: string; reason: string | null;
  captured_frames: number | null; recoverable_xruns: number | null; device_lost: boolean | null;
};
type DiagnosticSnapshot = {
  evidence_available: boolean;
  evidence_directory: string | null;
  audio_list_status: string | null;
  midi_list_status: string | null;
  audio_devices: AudioDevice[];
  midi_ports: MidiPort[];
  audio_capture: EvidenceSummary | null;
  latency: EvidenceSummary | null;
};
type EngineStatus = {
  running: boolean; device: string | null; sample_rate_hz: number; block_frames: number;
  audio_clock_samples: number; transport_samples: number; bpm: number; playing: boolean;
  loop_enabled: boolean; midi_ports: string[]; midi_events: number; output_peak: number;
  midi_profile: string; callback_error: boolean; cpu_percent: number | null; latency_ms: number | null;
};
type RuntimeStatus = {
  audio: EngineStatus | null; midi_connected: number; midi_ports: string[];
  midi_events_received: number; midi_events_dropped: number; capture_active: boolean;
  capture_path: string | null;
};
type ProjectDocument = {
  project_id: string; name: string; created_utc: string; modified_utc: string;
  active_revision: number; active_branch: string;
  tracks: { id: string; sequence_id: string; name: string; kind: string; ordinal: number }[];
  clips: { id: string; track_id: string; start: number; length: number; source: string | null }[];
  takes: { id: string; track_id: string | null; started_utc: string; status: string; resource_id: string | null }[];
};
type CaptureSummary = {
  path: string; captured_frames: number; dropped_samples: number; callback_error: boolean;
  device_lost: boolean; startup_xruns: number; recoverable_xruns: number; result: string;
};

const emptySnapshot: DiagnosticSnapshot = {
  evidence_available: false, evidence_directory: null, audio_list_status: null, midi_list_status: null,
  audio_devices: [], midi_ports: [], audio_capture: null, latency: null,
};

const inventory = [
  { name: "MPC Studio 2", family: "AKAI", pattern: /mpc\s*studio(?:\s*2)?/i },
  { name: "MPK Mini", family: "AKAI", pattern: /mpk\s*mini/i },
  { name: "Launchkey 49", family: "NOVATION", pattern: /launchkey\s*49|lkmk3\s*midi/i },
  { name: "Micrófono", family: "AUDIO IN", pattern: /microphone|micrófono|\bmic\b/i },
  { name: "MiniFuse 2", family: "INTERFAZ", pattern: /minifuse\s*2/i },
];

function StatusMark({ value, prefix }: { value: string; prefix?: string }) {
  const normalized = value.trim().toLowerCase();
  const tone = normalized === "ok" || normalized === "ok_con_discontinuidades" ? "ok" : normalized === "fallo" || normalized === "error" ? "error" : "pending";
  const label = normalized === "ok_con_discontinuidades" ? "OK (con discontinuidades)" : normalized === "ok" ? "OK" : normalized === "fallo" ? "FALLO" : value;
  return <span className={`status-mark status-${tone}`}><i aria-hidden="true" />{prefix ? `${prefix}: ` : ""}{label}</span>;
}

export default function App() {
  const tauriAvailable = isTauri();
  const [snapshot, setSnapshot] = useState<DiagnosticSnapshot>(emptySnapshot);
  const [loading, setLoading] = useState(false);
  const [updatedAt, setUpdatedAt] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [runtime, setRuntime] = useState<RuntimeStatus | null>(null);
  const [project, setProject] = useState<ProjectDocument | null>(null);
  const [projectPath, setProjectPath] = useState("session.nmp");
  const [capturePath, setCapturePath] = useState("recordings/take-01.wav");
  const [actionMessage, setActionMessage] = useState<string | null>(null);
  const [captureResult, setCaptureResult] = useState<CaptureSummary | null>(null);

  const refresh = useCallback(async () => {
    if (!tauriAvailable) return;
    setLoading(true);
    setError(null);
    try {
      setSnapshot(await invoke<DiagnosticSnapshot>("read_h0_diagnostics"));
      setUpdatedAt(new Date().toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit", second: "2-digit" }));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, [tauriAvailable]);

  useEffect(() => { void refresh(); }, [refresh]);

  const refreshRuntime = useCallback(async () => {
    if (!tauriAvailable) return;
    try { setRuntime(await invoke<RuntimeStatus>("runtime_status")); } catch { /* Keep the last native snapshot visible. */ }
  }, [tauriAvailable]);
  useEffect(() => {
    void refreshRuntime();
    if (!tauriAvailable) return;
    const timer = window.setInterval(() => void refreshRuntime(), 500);
    return () => window.clearInterval(timer);
  }, [refreshRuntime, tauriAvailable]);

  const runAction = async (action: () => Promise<unknown>, success: string) => {
    setActionMessage(null);
    try { await action(); setActionMessage(success); await refreshRuntime(); }
    catch (cause) { setActionMessage(`Error · ${cause instanceof Error ? cause.message : String(cause)}`); }
  };
  const startEngine = () => runAction(() => invoke("audio_engine_start", { device: null }), "Motor de audio iniciado");
  const transport = (command: string, value?: number) => runAction(() => invoke("audio_engine_command", { command, value: value ?? null }), "Transporte actualizado");
  const saveSession = () => runAction(async () => {
    const document = project ?? await invoke<ProjectDocument>("project_new", { name: "F0 Session" });
    await invoke("project_save", { path: projectPath, project: document });
    setProject(document);
  }, `Sesión guardada · ${projectPath}`);
  const openSession = () => runAction(async () => {
    const document = await invoke<ProjectDocument>("project_open", { path: projectPath });
    setProject(document);
  }, `Sesión abierta · ${projectPath}`);
  const startCapture = () => runAction(async () => {
    setCaptureResult(null);
    return invoke("capture_start", { path: capturePath });
  }, "Captura física iniciada");
  const stopCapture = () => runAction(async () => {
    const result = await invoke<{ capture: CaptureSummary; project: ProjectDocument | null }>("capture_stop");
    if (result.project) setProject(result.project);
    setCaptureResult(result.capture);
    return result;
  }, "Captura cerrada en WAV");

  const evidenceNames = useMemo(() => [
    ...snapshot.audio_devices.map((device) => device.name),
    ...snapshot.midi_ports.map((port) => port.name),
  ], [snapshot.audio_devices, snapshot.midi_ports]);
  const interfaceInput = snapshot.audio_devices.find(
    (device) => /minifuse\s*2/i.test(device.name) && device.input_channels > 0,
  );
  const captureDevice = snapshot.audio_capture?.device ?? null;
  const captureRoute = /mix\s*5\/6/i.test(captureDevice ?? "")
    ? "Loopback · Mix 5/6"
    : /input\s*1\/2/i.test(captureDevice ?? "")
      ? "Entrada física · Input 1/2"
      : null;

  return (
    <main className="shell" aria-labelledby="title">
      <header className="topline">
        <div className="identity">
          <span className="brand-code">NM / H0</span>
          <h1 id="title">NEXUS MUSIC</h1>
          <span className="revision">ARQUITECTURA · REVISIÓN 1.2</span>
        </div>
        <div className="runtime">
          <span className={`runtime-led ${tauriAvailable ? "led-ok" : "led-warn"}`} aria-hidden="true" />
          <span>{tauriAvailable ? "FASE H0 · DIAGNÓSTICO" : "Modo navegador (sin backend Tauri)"}</span>
          <span className="version">SHELL v0.1.0</span>
        </div>
      </header>

      {!tauriAvailable && <div className="notice" role="status">Vista de solo lectura disponible dentro del shell Tauri.</div>}
      {error && <div className="notice notice-error" role="alert">No se pudieron leer las evidencias · {error}</div>}

      <section className="diagnostics" aria-label="Diagnóstico de dispositivos">
        <div className="section-heading">
          <div><span className="eyebrow">01 — EVIDENCIA LOCAL</span><h2>Estado del sistema</h2></div>
          <span className="evidence-state">{snapshot.evidence_available ? "EVIDENCIA DISPONIBLE" : "SIN EVIDENCIA"}</span>
        </div>
        <div className="readout-grid">
          <section className="readout" aria-labelledby="audio-title">
            <div className="readout-heading"><span className="index">A / 01</span><h3 id="audio-title">Dispositivos de audio</h3></div>
            {snapshot.audio_devices.length ? <>
              <p className="quantity">{snapshot.audio_devices.length} dispositivos</p>
              <ul className="data-list">{snapshot.audio_devices.map((device, index) => <li key={`${device.host}-${device.name}-${index}`}><span>{device.name}</span><small>{device.input_channels} IN · {device.output_channels} OUT</small></li>)}</ul>
            </> : <p className="empty">Ejecuta <code>nexus-probe audio list</code></p>}
          </section>
          <section className="readout" aria-labelledby="midi-title">
            <div className="readout-heading"><span className="index">M / 02</span><h3 id="midi-title">Puertos MIDI</h3></div>
            {snapshot.midi_ports.length ? <>
              <p className="quantity">{snapshot.midi_ports.length} puertos</p>
              <ul className="data-list">{snapshot.midi_ports.map((port, index) => <li key={`${port.direction}-${port.name}-${index}`}><span>{port.name}</span><small>{port.direction}{port.manufacturer ? ` · ${port.manufacturer}` : ""}</small></li>)}</ul>
            </> : <p className="empty">Ejecuta <code>nexus-probe midi list</code></p>}
          </section>
          <section className="readout compact-readout" aria-labelledby="capture-title">
            <div className="readout-heading"><span className="index">C / 03</span><h3 id="capture-title">Captura de audio</h3></div>
            <StatusMark value={snapshot.audio_capture?.result ?? "pendiente"} prefix="Captura" />
            <p className="detail">{captureDevice ?? "Sin evidencia de captura"}</p>
            {captureRoute && <p className="route-kind">Ruta · {captureRoute}</p>}
            {snapshot.audio_capture?.reason && <p className="reason">{snapshot.audio_capture.reason}</p>}
          </section>
          <section className="readout compact-readout" aria-labelledby="latency-title">
            <div className="readout-heading"><span className="index">L / 04</span><h3 id="latency-title">Latencia</h3></div>
            <StatusMark value={snapshot.latency?.result ?? "pendiente por ADR 0002"} />
            <p className="detail">Pendiente por ADR 0002</p>
            {snapshot.latency?.reason && <p className="reason">{snapshot.latency.reason}</p>}
          </section>
        </div>
      </section>

      <section className="inventory" aria-labelledby="inventory-title">
        <div className="section-heading inventory-heading">
          <div><span className="eyebrow">02 — INVENTARIO</span><h2 id="inventory-title">Equipo de referencia</h2></div>
          <span className="legend"><i className="dot dot-on" /> detectado <i className="dot dot-off" /> no detectado</span>
        </div>
        <ul className="inventory-list">
          {inventory.map((item) => {
            const detectedByInterface = item.name === "Micrófono" && interfaceInput !== undefined;
            const detected = detectedByInterface || evidenceNames.some((name) => item.pattern.test(name));
            const stateLabel = detectedByInterface
              ? `Detectado vía interfaz (${/input\s*1\/2/i.test(interfaceInput.name) ? "Input 1/2 · " : "Entrada analógica · "}MiniFuse 2)`
              : detected ? "Detectado" : "No detectado";
            return <li key={item.name}>
              <span className="inventory-family">{item.family}</span><span className="inventory-name">{item.name}</span>
              <span className={`inventory-state ${detected ? "is-detected" : "is-missing"}`}><i className="dot" />{stateLabel}</span>
            </li>;
          })}
        </ul>
        <p className="footnote">Launchkey MK3 se reporta por driver como LKMK3 MIDI.</p>
        <p className="footnote">El micrófono se infiere de una entrada MiniFuse 2 con canales IN disponibles.</p>
      </section>

      <section className="f0-console" aria-label="Controles F0">
        <div className="section-heading"><div><span className="eyebrow">03 — F0 · SESIÓN INDIVIDUAL</span><h2>Audio, transporte y proyecto</h2></div><span className={`evidence-state ${runtime?.audio?.running ? "active-state" : ""}`}>{runtime?.audio?.running ? "MOTOR ACTIVO" : "MOTOR DETENIDO"}</span></div>
        <div className="engine-strip">
          <div><span className="control-label">DISPOSITIVO</span><strong>{runtime?.audio?.device ?? "Sin abrir"}</strong></div>
          <div><span className="control-label">FORMATO / BLOQUE SOLICITADO</span><strong>{runtime?.audio ? `${runtime.audio.sample_rate_hz} Hz · ${runtime.audio.block_frames} frames` : "--"}</strong></div>
          <div><span className="control-label">RELOJ AUDIO</span><strong>{runtime?.audio ? `${runtime.audio.audio_clock_samples.toLocaleString("es")} muestras` : "--"}</strong></div>
          <div><span className="control-label">CPU / LATENCIA</span><strong>{runtime?.audio?.cpu_percent == null ? "--" : `${runtime.audio.cpu_percent.toFixed(1)} %`} / {runtime?.audio?.latency_ms == null ? "--" : `${runtime.audio.latency_ms.toFixed(2)} ms`}</strong></div>
        </div>
        <div className="control-row">
          <button type="button" disabled={!tauriAvailable || !!runtime?.audio} onClick={() => void startEngine()}>Abrir MiniFuse / Audio</button>
          <button type="button" disabled={!runtime?.audio} onClick={() => void transport("play")}>Play</button>
          <button type="button" disabled={!runtime?.audio} onClick={() => void transport("pause")}>Pause</button>
          <button type="button" disabled={!runtime?.audio} onClick={() => void transport("stop")}>Stop</button>
          <label className="inline-control">BPM <input type="number" min="20" max="300" defaultValue="122" onBlur={(event) => { if (runtime?.audio && event.currentTarget.value) void transport("bpm", Number(event.currentTarget.value)); }} /></label>
          <span className="meter-signature">4/4</span>
          <button type="button" disabled={!runtime?.audio} onClick={() => void transport(runtime?.audio?.loop_enabled ? "loop_off" : "loop_on")}>{runtime?.audio?.loop_enabled ? "Loop ON" : "Loop OFF"}</button>
          <label className="inline-control">PERFIL
            <select disabled={!runtime?.audio} value={runtime?.audio?.midi_profile ?? "SOFTWARE"} onChange={(event) => { const value = ({ SOFTWARE: 0, AKAI: 1, NOVATION: 2, HYBRID: 3 } as const)[event.target.value as "SOFTWARE" | "AKAI" | "NOVATION" | "HYBRID"]; void transport("profile", value); }}>
              <option>SOFTWARE</option><option>AKAI</option><option>NOVATION</option><option>HYBRID</option>
            </select>
          </label>
        </div>
        <div className="engine-strip midi-strip">
          <div><span className="control-label">MIDI</span><strong>{runtime?.midi_connected ?? 0} puertos conectados</strong></div>
          <div><span className="control-label">EVENTOS</span><strong>{runtime?.midi_events_received ?? 0} recibidos · {runtime?.midi_events_dropped ?? 0} perdidos</strong></div>
          <div className="midi-port-list"><span className="control-label">ENTRADAS</span><strong>{runtime?.midi_ports.join(" · ") || "Sin controladores conectados"}</strong></div>
        </div>
        <div className="control-row file-controls">
          <label className="path-control">PROYECTO .NMP <input value={projectPath} onChange={(event) => setProjectPath(event.target.value)} /></label>
          <button type="button" disabled={!tauriAvailable} onClick={() => void saveSession()}>Guardar SQLite</button>
          <button type="button" disabled={!tauriAvailable} onClick={() => void openSession()}>Abrir SQLite</button>
          <span className="session-summary">{project ? `${project.name} · ${project.tracks.length} pistas · ${project.clips.length} clips · ${project.takes.length} tomas` : "Sin sesión cargada"}</span>
        </div>
        <div className="control-row file-controls">
          <label className="path-control">WAV · INPUT 1/2 <input value={capturePath} onChange={(event) => setCapturePath(event.target.value)} /></label>
          {!runtime?.capture_active
            ? <button type="button" disabled={!tauriAvailable} onClick={() => void startCapture()}>Grabar toma</button>
            : <button type="button" onClick={() => void stopCapture()}>Detener y cerrar WAV</button>}
          <span className="session-summary">{runtime?.capture_active ? `Capturando · ${runtime.capture_path}` : captureResult ? `Captura · ${captureResult.captured_frames} frames` : "Captura inactiva"}</span>
          {!runtime?.capture_active && captureResult && <StatusMark value={captureResult.result} prefix="Captura" />}
        </div>
        {actionMessage && <p className="action-message" role="status">{actionMessage}</p>}
        {runtime?.audio?.callback_error && <p className="notice notice-error">El driver notificó un error de callback. Detén el motor y revisa el dispositivo.</p>}
      </section>

      <footer className="footer">
        <div className="footer-meta"><span>LECTURA LOCAL · {updatedAt ? `ACTUALIZADO ${updatedAt}` : "SIN ACTUALIZAR"}</span><span>{snapshot.evidence_directory ?? "H0/evidence no localizado"}</span></div>
        <button type="button" onClick={() => void refresh()} disabled={!tauriAvailable || loading}>
          <span aria-hidden="true">↻</span>{loading ? "Leyendo…" : "Actualizar datos"}
        </button>
      </footer>
    </main>
  );
}

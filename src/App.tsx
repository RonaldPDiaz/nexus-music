import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

type AudioDevice = { host: string; name: string; input_channels: number; output_channels: number };
type MidiPort = { name: string; direction: string; manufacturer: string | null };
type EvidenceSummary = { command: string; date_utc: string; device: string | null; result: string; reason: string | null };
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

function StatusMark({ value }: { value: string }) {
  const normalized = value.trim().toLowerCase();
  const tone = normalized === "ok" ? "ok" : normalized === "fallo" || normalized === "error" ? "error" : "pending";
  return <span className={`status-mark status-${tone}`}><i aria-hidden="true" />{value}</span>;
}

export default function App() {
  const tauriAvailable = isTauri();
  const [snapshot, setSnapshot] = useState<DiagnosticSnapshot>(emptySnapshot);
  const [loading, setLoading] = useState(false);
  const [updatedAt, setUpdatedAt] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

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
            <StatusMark value={snapshot.audio_capture?.result ?? "pendiente"} />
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

      <footer className="footer">
        <div className="footer-meta"><span>LECTURA LOCAL · {updatedAt ? `ACTUALIZADO ${updatedAt}` : "SIN ACTUALIZAR"}</span><span>{snapshot.evidence_directory ?? "H0/evidence no localizado"}</span></div>
        <button type="button" onClick={() => void refresh()} disabled={!tauriAvailable || loading}>
          <span aria-hidden="true">↻</span>{loading ? "Leyendo…" : "Actualizar datos"}
        </button>
      </footer>
    </main>
  );
}

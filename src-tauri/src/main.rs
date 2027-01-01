#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use audio_engine::{
    AudioRuntime, CaptureResult, CaptureSession, EngineCommand, EngineStatus, MIDI_QUEUE_CAPACITY,
};
use contracts::MidiEvent;
use midi_engine::MidiRuntime;
use project_store::{ProjectClip, ProjectDocument, ProjectTake};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{atomic::AtomicU64, Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct AppState {
    audio: Mutex<Option<AudioRuntime>>,
    midi: Mutex<Option<MidiRuntime>>,
    capture: Mutex<Option<CaptureSession>>,
    capture_started_utc: Mutex<Option<String>>,
    project: Mutex<Option<ProjectDocument>>,
}

#[derive(Debug, Serialize)]
struct RuntimeStatus {
    audio: Option<EngineStatus>,
    midi_connected: usize,
    midi_ports: Vec<String>,
    midi_events_received: u64,
    midi_events_dropped: u64,
    capture_active: bool,
    capture_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct CaptureStopResponse {
    capture: CaptureResult,
    project: Option<ProjectDocument>,
}

#[tauri::command]
fn audio_engine_start(
    device: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<EngineStatus, String> {
    let mut audio_slot = state
        .audio
        .lock()
        .map_err(|_| "Estado de audio envenenado")?;
    if let Some(audio) = audio_slot.as_ref() {
        return Ok(audio.status());
    }
    let clock = Arc::new(AtomicU64::new(0));
    let mut midi = MidiRuntime::connect_detected(clock.clone())?;
    let consumers = midi.take_consumers();
    let inputs = consumers.into_iter().collect::<Vec<(
        String,
        contracts::SpscConsumer<MidiEvent, MIDI_QUEUE_CAPACITY>,
    )>>();
    let audio = AudioRuntime::open(device.as_deref(), inputs, clock)?;
    let status = audio.status();
    *state.midi.lock().map_err(|_| "Estado MIDI envenenado")? = Some(midi);
    *audio_slot = Some(audio);
    Ok(status)
}

#[tauri::command]
fn audio_engine_command(
    command: String,
    value: Option<u16>,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let command = match command.as_str() {
        "play" => EngineCommand::Play,
        "pause" => EngineCommand::Pause,
        "stop" => EngineCommand::Stop,
        "bpm" => EngineCommand::SetBpm(value.ok_or("Falta BPM")?),
        "loop_on" => EngineCommand::SetLoop(true),
        "loop_off" => EngineCommand::SetLoop(false),
        "profile" => EngineCommand::SetMidiProfile(value.ok_or("Falta perfil MIDI")? as u8),
        _ => return Err("Comando de transporte desconocido".into()),
    };
    state
        .audio
        .lock()
        .map_err(|_| "Estado de audio envenenado")?
        .as_mut()
        .ok_or("Motor de audio detenido")?
        .command(command)
}

#[tauri::command]
fn runtime_status(state: tauri::State<'_, AppState>) -> Result<RuntimeStatus, String> {
    let audio = state
        .audio
        .lock()
        .map_err(|_| "Estado de audio envenenado")?
        .as_ref()
        .map(AudioRuntime::status);
    let midi_guard = state.midi.lock().map_err(|_| "Estado MIDI envenenado")?;
    let (midi_connected, midi_ports, midi_events_received, midi_events_dropped) = midi_guard
        .as_ref()
        .map(|midi| {
            (
                midi.connected(),
                midi.ports().to_vec(),
                midi.event_count(),
                midi.dropped_count(),
            )
        })
        .unwrap_or_default();
    let capture_guard = state
        .capture
        .lock()
        .map_err(|_| "Estado de captura envenenado")?;
    let capture_active = capture_guard.is_some();
    let capture_path = capture_guard.as_ref().map(CaptureSession::path);
    Ok(RuntimeStatus {
        audio,
        midi_connected,
        midi_ports,
        midi_events_received,
        midi_events_dropped,
        capture_active,
        capture_path,
    })
}

#[tauri::command]
fn capture_start(path: String, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let mut slot = state
        .capture
        .lock()
        .map_err(|_| "Estado de captura envenenado")?;
    if slot.is_some() {
        return Err("Ya hay una captura en curso".into());
    }
    let capture = CaptureSession::start(path)?;
    let file = capture.path();
    *state
        .capture_started_utc
        .lock()
        .map_err(|_| "Estado de captura envenenado")? = Some(current_utc());
    *slot = Some(capture);
    Ok(file)
}

#[tauri::command]
fn capture_stop(state: tauri::State<'_, AppState>) -> Result<CaptureStopResponse, String> {
    let capture = state
        .capture
        .lock()
        .map_err(|_| "Estado de captura envenenado")?
        .take()
        .ok_or("No hay captura en curso")?;
    let started_utc = state
        .capture_started_utc
        .lock()
        .map_err(|_| "Estado de captura envenenado")?
        .take()
        .unwrap_or_else(current_utc);
    let result = capture.stop()?;
    let mut project_guard = state
        .project
        .lock()
        .map_err(|_| "Estado del proyecto envenenado")?;
    if let Some(project) = project_guard.as_mut() {
        let clip_start = project
            .clips
            .iter()
            .map(|clip| clip.start.saturating_add(clip.length))
            .max()
            .unwrap_or(0);
        if let Some(track) = project.tracks.first() {
            let take_id = format!("take-{}", project.takes.len() + 1);
            let track_id = track.id.clone();
            project.takes.push(ProjectTake {
                id: take_id.clone(),
                track_id: Some(track_id.clone()),
                started_utc,
                status: result.result.clone(),
                resource_id: Some(result.path.clone()),
            });
            if result.captured_frames > 0 {
                project.clips.push(ProjectClip {
                    id: format!("clip-{take_id}"),
                    track_id,
                    start: clip_start,
                    length: result.captured_frames.min(i64::MAX as u64) as i64,
                    source: Some(take_id),
                });
            }
        }
    }
    Ok(CaptureStopResponse {
        capture: result,
        project: project_guard.clone(),
    })
}

#[tauri::command]
fn project_new(name: String, state: tauri::State<'_, AppState>) -> Result<ProjectDocument, String> {
    let project = ProjectDocument::empty(name, current_utc());
    *state
        .project
        .lock()
        .map_err(|_| "Estado del proyecto envenenado")? = Some(project.clone());
    Ok(project)
}

#[tauri::command]
fn project_save(
    path: String,
    mut project: ProjectDocument,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if Path::new(&path)
        .extension()
        .and_then(|extension| extension.to_str())
        != Some("nmp")
    {
        return Err("El archivo de proyecto debe usar la extensión .nmp".into());
    }
    project.modified_utc = current_utc();
    project_store::save_project(&path, &project).map_err(|error| error.to_string())?;
    *state
        .project
        .lock()
        .map_err(|_| "Estado del proyecto envenenado")? = Some(project);
    Ok(())
}

#[tauri::command]
fn project_open(
    path: String,
    state: tauri::State<'_, AppState>,
) -> Result<ProjectDocument, String> {
    if !Path::new(&path).is_file() {
        return Err(format!("No existe el proyecto {path}"));
    }
    let project = project_store::load_project(&path).map_err(|error| error.to_string())?;
    *state
        .project
        .lock()
        .map_err(|_| "Estado del proyecto envenenado")? = Some(project.clone());
    Ok(project)
}

fn current_utc() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 86_400;
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

#[derive(Debug, Serialize)]
struct AudioDevice {
    host: String,
    name: String,
    input_channels: u64,
    output_channels: u64,
}

#[derive(Debug, Serialize)]
struct MidiPort {
    name: String,
    direction: String,
    manufacturer: Option<String>,
}

#[derive(Debug, Serialize)]
struct EvidenceSummary {
    command: String,
    date_utc: String,
    device: Option<String>,
    result: String,
    reason: Option<String>,
    captured_frames: Option<u64>,
    recoverable_xruns: Option<u64>,
    device_lost: Option<bool>,
}

#[derive(Debug, Serialize)]
struct EvidenceRecord {
    command: String,
    date_utc: String,
    device: Option<String>,
    result: String,
    reason: Option<String>,
    data: Value,
    #[serde(skip)]
    order: u128,
}

#[derive(Debug, Serialize)]
struct DiagnosticSnapshot {
    evidence_available: bool,
    evidence_directory: Option<String>,
    audio_list_status: Option<String>,
    midi_list_status: Option<String>,
    audio_devices: Vec<AudioDevice>,
    midi_ports: Vec<MidiPort>,
    audio_capture: Option<EvidenceSummary>,
    latency: Option<EvidenceSummary>,
}

#[tauri::command]
async fn read_h0_diagnostics() -> Result<DiagnosticSnapshot, String> {
    tauri::async_runtime::spawn_blocking(read_h0_diagnostics_from_disk)
        .await
        .map_err(|error| error.to_string())?
}

fn read_h0_diagnostics_from_disk() -> Result<DiagnosticSnapshot, String> {
    let Some(evidence_dir) = find_evidence_dir() else {
        return Ok(DiagnosticSnapshot {
            evidence_available: false,
            evidence_directory: None,
            audio_list_status: None,
            midi_list_status: None,
            audio_devices: Vec::new(),
            midi_ports: Vec::new(),
            audio_capture: None,
            latency: None,
        });
    };

    let mut records = Vec::new();
    for path in json_files(&evidence_dir) {
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                if let Some(command) = value.get("command").and_then(Value::as_str) {
                    let date_utc = value
                        .pointer("/metadata/date_utc")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let filename_order = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .and_then(|stem| stem.split('-').next())
                        .and_then(|part| part.parse::<u128>().ok())
                        .unwrap_or(0);
                    let order = if filename_order < 1_000_000_000_000 {
                        filename_order.saturating_mul(1_000_000_000)
                    } else {
                        filename_order
                    };
                    records.push(EvidenceRecord {
                        command: command.to_owned(),
                        date_utc,
                        device: value
                            .get("device")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        result: value
                            .get("result")
                            .and_then(Value::as_str)
                            .unwrap_or("pendiente")
                            .to_owned(),
                        reason: value
                            .pointer("/data/reason")
                            .or_else(|| value.pointer("/data/message"))
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        data: value.get("data").cloned().unwrap_or(Value::Null),
                        order,
                    });
                }
            }
        }
    }
    records.sort_by_key(|record| record.order);

    let latest_audio = records
        .iter()
        .rev()
        .find(|record| record.command == "audio list");
    let latest_midi = records
        .iter()
        .rev()
        .find(|record| record.command == "midi list");
    let audio_capture = records
        .iter()
        .rev()
        .find(|record| record.command == "audio capture")
        .map(to_summary);
    let latency = records
        .iter()
        .rev()
        .find(|record| record.command == "latency run")
        .map(to_summary);

    let mut audio_devices = Vec::new();
    if let Some(record) = latest_audio {
        if let Some(hosts) = record.data.as_array() {
            for host in hosts {
                let host_name = host
                    .get("host")
                    .and_then(Value::as_str)
                    .unwrap_or("desconocido");
                if let Some(devices) = host.get("devices").and_then(Value::as_array) {
                    for device in devices {
                        if let Some(name) = device.get("name").and_then(Value::as_str) {
                            audio_devices.push(AudioDevice {
                                host: host_name.to_owned(),
                                name: name.to_owned(),
                                input_channels: device
                                    .get("input_channels")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                output_channels: device
                                    .get("output_channels")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                            });
                        }
                    }
                }
            }
        }
    }

    let mut midi_ports = Vec::new();
    if let Some(record) = latest_midi {
        if let Some(ports) = record.data.as_array() {
            for port in ports {
                if let Some(name) = port.get("name").and_then(Value::as_str) {
                    midi_ports.push(MidiPort {
                        name: name.to_owned(),
                        direction: port
                            .get("direction")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_owned(),
                        manufacturer: port
                            .get("manufacturer")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    });
                }
            }
        }
    }

    Ok(DiagnosticSnapshot {
        evidence_available: !records.is_empty(),
        evidence_directory: Some(evidence_dir.display().to_string()),
        audio_list_status: latest_audio.map(|record| record.result.clone()),
        midi_list_status: latest_midi.map(|record| record.result.clone()),
        audio_devices,
        midi_ports,
        audio_capture,
        latency,
    })
}

fn to_summary(record: &EvidenceRecord) -> EvidenceSummary {
    let frames = record.data.get("captured_frames").and_then(Value::as_u64);
    let device_lost = record.data.get("device_lost").and_then(Value::as_bool);
    let errors = record.data.get("errors").and_then(Value::as_array);
    let legacy_xrun_only = errors.is_some_and(|errors| {
        !errors.is_empty()
            && errors.iter().all(|error| {
                error.as_str().is_some_and(|message| {
                    let lower = message.to_ascii_lowercase();
                    lower.contains("underrun") || lower.contains("overrun")
                })
            })
    });
    let result = if record.command == "audio capture"
        && record.result == "fallo"
        && frames.is_some_and(|count| count > 0)
        && device_lost != Some(true)
        && legacy_xrun_only
    {
        "ok_con_discontinuidades".to_owned()
    } else {
        record.result.clone()
    };
    let recoverable_xruns = record
        .data
        .get("recoverable_xruns")
        .and_then(Value::as_u64)
        .or_else(|| legacy_xrun_only.then_some(errors.map_or(0, |items| items.len() as u64)));
    EvidenceSummary {
        command: record.command.clone(),
        date_utc: record.date_utc.clone(),
        device: record.device.clone(),
        result,
        reason: record.reason.clone(),
        captured_frames: frames,
        recoverable_xruns,
        device_lost,
    }
}

#[cfg(test)]
mod capture_evidence_tests {
    use super::*;

    #[test]
    fn legacy_xrun_with_written_frames_is_recoverable() {
        let summary = to_summary(&EvidenceRecord {
            command: "audio capture".into(),
            date_utc: "".into(),
            device: Some("Input 1/2 (Minifuse 2)".into()),
            result: "fallo".into(),
            reason: None,
            data: serde_json::json!({
                "captured_frames": 1439520,
                "errors": ["A buffer underrun or overrun occurred."]
            }),
            order: 0,
        });
        assert_eq!(summary.result, "ok_con_discontinuidades");
        assert_eq!(summary.captured_frames, Some(1_439_520));
    }

    #[test]
    fn zero_frames_or_device_loss_remains_fatal() {
        for data in [
            serde_json::json!({ "captured_frames": 0, "errors": ["overrun"] }),
            serde_json::json!({ "captured_frames": 100, "device_lost": true, "errors": ["overrun"] }),
        ] {
            let summary = to_summary(&EvidenceRecord {
                command: "audio capture".into(),
                date_utc: String::new(),
                device: None,
                result: "fallo".into(),
                reason: None,
                data,
                order: 0,
            });
            assert_eq!(summary.result, "fallo");
        }
    }
}

fn find_evidence_dir() -> Option<PathBuf> {
    let current = std::env::current_dir().ok()?;
    if let Some(path) = evidence_dir_from(&current) {
        return Some(path);
    }
    let executable = std::env::current_exe().ok()?;
    evidence_dir_from(&executable)
}

fn evidence_dir_from(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .map(|ancestor| ancestor.join("H0").join("evidence"))
        .find(|candidate| candidate.is_dir())
}

fn json_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(json_files(&path));
            } else if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
                files.push(path);
            }
        }
    }
    files
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            read_h0_diagnostics,
            audio_engine_start,
            audio_engine_command,
            runtime_status,
            capture_start,
            capture_stop,
            project_new,
            project_save,
            project_open
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar el panel de diagnóstico");
}

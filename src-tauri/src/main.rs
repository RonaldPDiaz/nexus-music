#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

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
    EvidenceSummary {
        command: record.command.clone(),
        date_utc: record.date_utc.clone(),
        device: record.device.clone(),
        result: record.result.clone(),
        reason: record.reason.clone(),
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
        .invoke_handler(tauri::generate_handler![read_h0_diagnostics])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar el panel de diagnóstico");
}

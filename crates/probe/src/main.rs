use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

fn main() {
    if let Err(e) = run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let command = args.iter().take(2).cloned().collect::<Vec<_>>().join(" ");
        if (command == "latency run" && e.starts_with("La medición de retorno físico"))
            || (command == "audio capture" && e.starts_with("captura fallo:"))
        {
            std::process::exit(2);
        }
        let device = arg(&args, "--device").or_else(|| arg(&args, "--port"));
        let failure = serde_json::json!({"code":"PROBE_FAILED","message":e,"recoverable":true});
        let record = serde_json::json!({"metadata":evidence::metadata(),"command":command,"device":device,"result":"fallo","data":failure});
        println!(
            "{}",
            serde_json::to_string_pretty(&record).unwrap_or_else(|_| "{}".into())
        );
        let _ = evidence::save_evidence(
            Path::new("H0/evidence"),
            &command,
            record["device"].as_str(),
            "fallo",
            &failure,
        );
        std::process::exit(2);
    }
}

const CAPTURE_STARTUP_GRACE: Duration = Duration::from_millis(250);

fn record_capture_error(
    errors: &Arc<Mutex<Vec<String>>>,
    started: &Arc<Mutex<Option<Instant>>>,
    error: String,
) {
    let is_xrun = {
        let lower = error.to_ascii_lowercase();
        lower.contains("underrun") || lower.contains("overrun") || lower.contains("buffer xrun")
    };
    let startup = started
        .lock()
        .unwrap()
        .map(|instant| instant.elapsed() <= CAPTURE_STARTUP_GRACE)
        .unwrap_or(true);
    let tag = if is_xrun && startup {
        "startup-xrun"
    } else if is_xrun {
        "xrun"
    } else {
        "device-error"
    };
    errors.lock().unwrap().push(format!("[{tag}] {error}"));
}

fn capture_result(captured_frames: u64, errors: &[String]) -> &'static str {
    if captured_frames == 0
        || errors
            .iter()
            .any(|error| error.starts_with("[device-error]"))
    {
        "fallo"
    } else if errors.iter().any(|error| error.starts_with("[xrun]")) {
        "ok_con_discontinuidades"
    } else {
        "ok"
    }
}
fn run() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from("H0/evidence");
    match a.get(0).map(String::as_str) {
        Some("audio") if a.get(1).map(String::as_str) == Some("list") => audio_list(&root),
        Some("audio") if a.get(1).map(String::as_str) == Some("capture") => {
            audio_capture(&a[2..], &root)
        }
        Some("midi") if a.get(1).map(String::as_str) == Some("list") => midi_list(&root),
        Some("midi") if a.get(1).map(String::as_str) == Some("listen") => {
            midi_listen(&a[2..], &root)
        }
        Some("latency") if a.get(1).map(String::as_str) == Some("run") => latency(&a[2..], &root),
        Some("report") => report(arg(&a[1..], "--dir").map(PathBuf::from).unwrap_or(root)),
        _ => Err("uso: nexus-probe audio|midi|latency|report ...".into()),
    }
}
fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|x| x == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
}
fn evidence_output_path(path: PathBuf) -> PathBuf {
    if path.is_absolute() || path.starts_with("H0/evidence") {
        path
    } else {
        PathBuf::from("H0/evidence")
            .join(evidence::utc_date())
            .join(path)
    }
}
fn num(args: &[String], key: &str, default: u64) -> Result<u64, String> {
    match arg(args, key) {
        Some(v) => v.parse().map_err(|_| format!("valor inválido para {key}")),
        None => Ok(default),
    }
}
fn emit_save<T: Serialize>(
    root: &Path,
    cmd: &str,
    dev: Option<&str>,
    result: &str,
    value: &T,
) -> Result<(), String> {
    let json = serde_json::json!({"metadata": evidence::metadata(), "command":cmd,"device":dev,"result":result,"data":value});
    println!(
        "{}",
        serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?
    );
    evidence::save_evidence(root, cmd, dev, result, value).map_err(|e| e.to_string())?;
    Ok(())
}
#[derive(Serialize)]
struct HostDevices {
    host: String,
    devices: Vec<DeviceInfo>,
}
#[derive(Serialize)]
struct RateRange {
    min_hz: u32,
    max_hz: u32,
}
#[derive(Serialize)]
struct DeviceInfo {
    name: String,
    input_channels: u16,
    output_channels: u16,
    input_rate_ranges_hz: Vec<RateRange>,
    output_rate_ranges_hz: Vec<RateRange>,
    default_block_frames: Option<u32>,
    default_sample_rate_hz: Option<u32>,
    default_sample_format: Option<String>,
}
fn audio_list(root: &Path) -> Result<(), String> {
    let mut all = Vec::new();
    for id in cpal::available_hosts() {
        let Ok(host) = cpal::host_from_id(id) else {
            continue;
        };
        let mut devices = Vec::new();
        if let Ok(iter) = host.devices() {
            for d in iter {
                let name = d
                    .description()
                    .map(|x| x.name().to_owned())
                    .unwrap_or_else(|_| "<nombre no disponible>".into());
                let mut ins = 0;
                let mut outs = 0;
                let mut input_rates = Vec::new();
                let mut output_rates = Vec::new();
                if let Ok(cs) = d.supported_input_configs() {
                    for c in cs {
                        ins = ins.max(c.channels());
                        input_rates.push(RateRange {
                            min_hz: c.min_sample_rate(),
                            max_hz: c.max_sample_rate(),
                        });
                    }
                }
                if let Ok(cs) = d.supported_output_configs() {
                    for c in cs {
                        outs = outs.max(c.channels());
                        output_rates.push(RateRange {
                            min_hz: c.min_sample_rate(),
                            max_hz: c.max_sample_rate(),
                        });
                    }
                }
                input_rates.sort_by_key(|r| (r.min_hz, r.max_hz));
                input_rates.dedup_by_key(|r| (r.min_hz, r.max_hz));
                output_rates.sort_by_key(|r| (r.min_hz, r.max_hz));
                output_rates.dedup_by_key(|r| (r.min_hz, r.max_hz));
                let block = d
                    .default_input_config()
                    .ok()
                    .or_else(|| d.default_output_config().ok())
                    .map(|c| c.buffer_size().clone())
                    .and_then(|b| match b {
                        cpal::SupportedBufferSize::Range { min, max } if min == max => Some(min),
                        _ => None,
                    });
                let default_config = d
                    .default_input_config()
                    .ok()
                    .or_else(|| d.default_output_config().ok());
                let default_sample_rate_hz = default_config.as_ref().map(|c| c.sample_rate());
                let default_sample_format = default_config
                    .as_ref()
                    .map(|c| format!("{:?}", c.sample_format()));
                devices.push(DeviceInfo {
                    name,
                    input_channels: ins,
                    output_channels: outs,
                    input_rate_ranges_hz: input_rates,
                    output_rate_ranges_hz: output_rates,
                    default_block_frames: block,
                    default_sample_rate_hz,
                    default_sample_format,
                });
            }
        }
        all.push(HostDevices {
            host: format!("{:?}", id),
            devices,
        });
    }
    emit_save(root, "audio list", None, "ok", &all)
}
fn find_device(name: &str) -> Result<cpal::Device, String> {
    for id in cpal::available_hosts() {
        if let Ok(h) = cpal::host_from_id(id) {
            if let Ok(ds) = h.devices() {
                for d in ds {
                    if d.description().ok().map(|x| x.name().to_owned()).as_deref() == Some(name) {
                        return Ok(d);
                    }
                }
            }
        }
    }
    Err(format!("dispositivo de audio no encontrado: {name}"))
}
fn audio_capture(a: &[String], root: &Path) -> Result<(), String> {
    let name = arg(a, "--device").ok_or("falta --device")?;
    let rate = num(a, "--rate", 48000)? as u32;
    let seconds = num(a, "--seconds", 10)?;
    let expected = seconds.saturating_mul(rate as u64);
    let out = evidence_output_path(PathBuf::from(
        arg(a, "--out").unwrap_or_else(|| "take.wav".into()),
    ));
    let dev = find_device(&name)?;
    let channels = match arg(a, "--channels") {
        Some(value) => value
            .parse::<u16>()
            .map_err(|_| "valor inválido para --channels")?,
        None => dev
            .default_input_config()
            .map_err(|e| e.to_string())?
            .channels(),
    };
    let supported = dev
        .supported_input_configs()
        .map_err(|e| e.to_string())?
        .filter(|c| {
            c.channels() == channels && c.min_sample_rate() <= rate && c.max_sample_rate() >= rate
        })
        .max_by_key(|c| match c.sample_format() {
            cpal::SampleFormat::F32 => 4,
            cpal::SampleFormat::I16 => 3,
            cpal::SampleFormat::U16 => 2,
            cpal::SampleFormat::I32 => 1,
            _ => 0,
        })
        .ok_or("el dispositivo no admite esa frecuencia/cantidad de canales")?;
    let cfg = cpal::StreamConfig {
        channels,
        sample_rate: rate,
        buffer_size: cpal::BufferSize::Default,
    };
    let fmt = supported.sample_format();
    let reserve_samples = (expected as usize)
        .saturating_mul(channels as usize)
        .saturating_add(4096 * channels as usize);
    let samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(reserve_samples)));
    let errs = Arc::new(Mutex::new(Vec::<String>::new()));
    let stream_started = Arc::new(Mutex::new(None::<Instant>));
    let s = samples.clone();
    let er = errs.clone();
    let started_for_error = stream_started.clone();
    let stream = match fmt {
        cpal::SampleFormat::I8 => dev.build_input_stream(
            cfg,
            move |d: &[i8], _| {
                s.lock()
                    .unwrap()
                    .extend(d.iter().map(|x| *x as f32 / 128.0))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::F32 => dev.build_input_stream(
            cfg,
            move |d: &[f32], _| s.lock().unwrap().extend_from_slice(d),
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::I16 => dev.build_input_stream(
            cfg,
            move |d: &[i16], _| {
                s.lock()
                    .unwrap()
                    .extend(d.iter().map(|x| *x as f32 / 32768.0))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::U16 => dev.build_input_stream(
            cfg,
            move |d: &[u16], _| {
                s.lock()
                    .unwrap()
                    .extend(d.iter().map(|x| (*x as f32 - 32768.0) / 32768.0))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::I32 => dev.build_input_stream(
            cfg,
            move |d: &[i32], _| {
                s.lock()
                    .unwrap()
                    .extend(d.iter().map(|x| *x as f32 / 2_147_483_648.0))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::I64 => dev.build_input_stream(
            cfg,
            move |d: &[i64], _| {
                s.lock()
                    .unwrap()
                    .extend(d.iter().map(|x| *x as f32 / 9_223_372_036_854_775_808.0))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::U32 => dev.build_input_stream(
            cfg,
            move |d: &[u32], _| {
                s.lock().unwrap().extend(
                    d.iter()
                        .map(|x| (*x as f64 - 2_147_483_648.0) as f32 / 2_147_483_648.0),
                )
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::U64 => dev.build_input_stream(
            cfg,
            move |d: &[u64], _| {
                s.lock().unwrap().extend(d.iter().map(|x| {
                    (*x as f64 - 9_223_372_036_854_775_808.0) as f32 / 9_223_372_036_854_775_808.0
                }))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::F64 => dev.build_input_stream(
            cfg,
            move |d: &[f64], _| s.lock().unwrap().extend(d.iter().map(|x| *x as f32)),
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        cpal::SampleFormat::U8 => dev.build_input_stream(
            cfg,
            move |d: &[u8], _| {
                s.lock()
                    .unwrap()
                    .extend(d.iter().map(|x| (*x as f32 - 128.0) / 128.0))
            },
            move |e| record_capture_error(&er, &started_for_error, e.to_string()),
            None,
        ),
        _ => return Err(format!("formato de captura no admitido: {fmt:?}")),
    }
    .map_err(|e| e.to_string())?;
    let playback_requested = Instant::now();
    *stream_started.lock().unwrap() = Some(playback_requested);
    stream.play().map_err(|e| e.to_string())?;
    let first_callback_deadline = Instant::now() + Duration::from_secs(5);
    while samples.lock().unwrap().is_empty() && Instant::now() < first_callback_deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    if samples.lock().unwrap().is_empty() {
        return Err("el stream inició, pero no entregó frames dentro de 5 segundos".into());
    }
    let started = Instant::now();
    std::thread::sleep(Duration::from_secs(seconds));
    drop(stream);
    let ended = Instant::now();
    let mut data = samples.lock().unwrap().clone();
    data.truncate(expected as usize * channels as usize);
    let frames = data.len() / channels as usize;
    write_wav(&out, &data, rate, channels)?;
    let errors = errs.lock().unwrap().clone();
    #[derive(Serialize)]
    struct Capture {
        expected_frames: u64,
        captured_frames: u64,
        lost_frames: Option<u64>,
        frame_loss_reason: Option<String>,
        sample_rate_hz: u32,
        channels: u16,
        started_monotonic_ns: u128,
        ended_monotonic_ns: u128,
        errors: Vec<String>,
        startup_xruns: u64,
        recoverable_xruns: u64,
        device_lost: bool,
        result: String,
        wav: String,
    }
    let startup_xruns = errors
        .iter()
        .filter(|error| error.starts_with("[startup-xrun]"))
        .count() as u64;
    let recoverable_xruns = errors
        .iter()
        .filter(|error| error.starts_with("[xrun]"))
        .count() as u64;
    let device_lost = errors
        .iter()
        .any(|error| error.starts_with("[device-error]"));
    let status = capture_result(frames as u64, &errors);
    let result = Capture {
        expected_frames: expected,
        captured_frames: frames as u64,
        lost_frames: if recoverable_xruns == 0 && !device_lost {
            Some(expected.saturating_sub(frames as u64))
        } else {
            None
        },
        frame_loss_reason: if recoverable_xruns == 0 && !device_lost {
            None
        } else {
            Some("El driver notificó un problema de búfer. No puede determinarse cuántos frames se perdieron.".into())
        },
        sample_rate_hz: rate,
        channels,
        started_monotonic_ns: playback_requested
            .elapsed()
            .saturating_sub(ended.duration_since(started))
            .as_nanos(),
        ended_monotonic_ns: playback_requested.elapsed().as_nanos(),
        errors: errors.clone(),
        startup_xruns,
        recoverable_xruns,
        device_lost,
        result: status.into(),
        wav: out.display().to_string(),
    };
    emit_save(root, "audio capture", Some(&name), status, &result)?;
    if status != "fallo" {
        Ok(())
    } else {
        Err(format!("captura fallo: {}", errors.join("; ")))
    }
}
fn write_wav(path: &Path, data: &[f32], rate: u32, ch: u16) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = (data.len() * 2) as u32;
    let mut f = fs::File::create(path).map_err(|e| e.to_string())?;
    f.write_all(b"RIFF")
        .and_then(|_| f.write_all(&(36 + bytes).to_le_bytes()))
        .and_then(|_| f.write_all(b"WAVEfmt "))
        .and_then(|_| f.write_all(&16u32.to_le_bytes()))
        .and_then(|_| f.write_all(&1u16.to_le_bytes()))
        .and_then(|_| f.write_all(&ch.to_le_bytes()))
        .and_then(|_| f.write_all(&rate.to_le_bytes()))
        .and_then(|_| f.write_all(&(rate * ch as u32 * 2).to_le_bytes()))
        .and_then(|_| f.write_all(&(ch * 2).to_le_bytes()))
        .and_then(|_| f.write_all(&16u16.to_le_bytes()))
        .and_then(|_| f.write_all(b"data"))
        .and_then(|_| f.write_all(&bytes.to_le_bytes()))
        .map_err(|e| e.to_string())?;
    for v in data {
        f.write_all(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
            .map_err(|e| e.to_string())?
    }
    Ok(())
}

#[cfg(test)]
mod capture_tests {
    use super::capture_result;

    #[test]
    fn startup_overrun_does_not_fail_a_valid_take() {
        let errors = vec!["[startup-xrun] A buffer underrun or overrun occurred.".to_owned()];
        assert_eq!(capture_result(128, &errors), "ok");
    }

    #[test]
    fn later_overrun_is_a_recoverable_discontinuity() {
        let errors = vec!["[xrun] A buffer underrun or overrun occurred.".to_owned()];
        assert_eq!(capture_result(128, &errors), "ok_con_discontinuidades");
    }

    #[test]
    fn no_frames_or_device_error_is_fatal() {
        assert_eq!(capture_result(0, &[]), "fallo");
        assert_eq!(
            capture_result(128, &["[device-error] unavailable".to_owned()]),
            "fallo"
        );
    }
}

fn midi_list(root: &Path) -> Result<(), String> {
    #[derive(Serialize)]
    struct P {
        name: String,
        direction: String,
        manufacturer: Option<String>,
    }
    let mut ports = Vec::new();
    let i = midir::MidiInput::new("nexus-probe-list-in").map_err(|e| e.to_string())?;
    for p in i.ports() {
        ports.push(P {
            name: i.port_name(&p).unwrap_or_default(),
            direction: "input".into(),
            manufacturer: None,
        })
    }
    let o = midir::MidiOutput::new("nexus-probe-list-out").map_err(|e| e.to_string())?;
    for p in o.ports() {
        ports.push(P {
            name: o.port_name(&p).unwrap_or_default(),
            direction: "output".into(),
            manufacturer: None,
        })
    }
    emit_save(root, "midi list", None, "ok", &ports)
}
fn midi_listen(a: &[String], root: &Path) -> Result<(), String> {
    let name = arg(a, "--port").ok_or("falta --port")?;
    let seconds = num(a, "--seconds", 30)?;
    let out = evidence_output_path(PathBuf::from(
        arg(a, "--out").unwrap_or_else(|| "events.ndjson".into()),
    ));
    let input = midir::MidiInput::new("nexus-probe-listen").map_err(|e| e.to_string())?;
    let port = input
        .ports()
        .into_iter()
        .find(|p| input.port_name(p).ok().as_deref() == Some(&name))
        .ok_or(format!("puerto MIDI no encontrado: {name}"))?;
    let start = Instant::now();
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let ev = events.clone();
    let _conn = input
        .connect(
            &port,
            "nexus-probe",
            move |stamp, msg, _| {
                let ns = stamp as u128 * 1_000_000;
                let hex = msg
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join("");
                ev.lock().unwrap().push(format!(
                    "{{\"monotonic_ns\":{ns},\"length_bytes\":{},\"bytes_hex\":\"{hex}\"}}",
                    msg.len()
                ));
            },
            (),
        )
        .map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_secs(seconds));
    let lines = events.lock().unwrap().clone();
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        &out,
        lines.join("\n") + if lines.is_empty() { "" } else { "\n" },
    )
    .map_err(|e| e.to_string())?;
    #[derive(Serialize)]
    struct R {
        events: usize,
        path: String,
    }
    emit_save(
        root,
        "midi listen",
        Some(&name),
        "ok",
        &R {
            events: lines.len(),
            path: out.display().to_string(),
        },
    )?;
    let _ = start;
    Ok(())
}

fn latency(a: &[String], root: &Path) -> Result<(), String> {
    let name = arg(a, "--device").ok_or("falta --device")?;
    let rate = num(a, "--rate", 48000)?;
    let block = num(a, "--block", 256)?;
    let impulses = num(a, "--impulses", 1000)?;
    let runs = num(a, "--runs", 3)?;
    let seconds = num(a, "--seconds", 30)?;
    #[derive(Serialize)]
    struct Pending {
        status: &'static str,
        reason: String,
        requested_rate_hz: u64,
        block_frames: u64,
        impulses_per_run: u64,
        runs: u64,
        seconds_per_run: u64,
        measurements: Option<Vec<f64>>,
    }
    let result=Pending{status:"pendiente",reason:"La medición de retorno físico simultáneo requiere ruta de salida a referencia y entrada de monitorización, además del protocolo de 60 s de estabilización. Esta implementación no ha validado ese cableado ni captura duplex sincronizada, por lo que no publica cifras de latencia.".into(),requested_rate_hz:rate,block_frames:block,impulses_per_run:impulses,runs,seconds_per_run:seconds,measurements:None};
    emit_save(root, "latency run", Some(&name), "pendiente", &result)?;
    Err(result.reason)
}

fn report(dir: PathBuf) -> Result<(), String> {
    let mut items = Vec::new();
    if dir.exists() {
        for e in walk(&dir) {
            if e.extension().and_then(|x| x.to_str()) == Some("json") {
                if let Ok(v) = fs::read_to_string(&e).and_then(|s| {
                    serde_json::from_str::<serde_json::Value>(&s).map_err(std::io::Error::other)
                }) {
                    items.push(serde_json::json!({"date":v.pointer("/metadata/date_utc").cloned().unwrap_or_default(),"command":v.get("command").cloned().unwrap_or_default(),"device":v.get("device").cloned().unwrap_or(serde_json::Value::Null),"result":v.get("result").cloned().unwrap_or_default(),"reason":v.pointer("/data/reason").or_else(||v.pointer("/data/message")).cloned().unwrap_or(serde_json::Value::Null),"sort_order":e.file_stem().and_then(|x|x.to_str()).and_then(|x|x.split('-').next()).and_then(|x|x.parse::<u128>().ok()).unwrap_or(0),"path":e.display().to_string()}));
                }
            }
        }
    }
    items.sort_by_key(|v| {
        v.get("sort_order")
            .and_then(|x| x.as_u64())
            .unwrap_or_default()
    });
    let records: Vec<_> = items
        .iter()
        .cloned()
        .map(|mut item| {
            if let Some(object) = item.as_object_mut() {
                object.remove("sort_order");
            }
            item
        })
        .collect();
    let mut last = std::collections::BTreeMap::<String, serde_json::Value>::new();
    for mut item in items {
        if let Some(object) = item.as_object_mut() {
            object.remove("sort_order");
        }
        last.insert(item["command"].as_str().unwrap_or("").to_string(), item);
    }
    let result = serde_json::json!({"latest_by_subcommand":last.into_values().collect::<Vec<_>>(),"records":records});
    emit_save(&dir, "report", None, "ok", &result)
}
fn walk(path: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(read) = fs::read_dir(path) {
        for e in read.flatten() {
            let p = e.path();
            if p.is_dir() {
                v.extend(walk(&p))
            } else {
                v.push(p)
            }
        }
    }
    v
}

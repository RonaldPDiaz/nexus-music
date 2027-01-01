use contracts::{spsc, MidiEvent, SpscConsumer, SpscProducer};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub const SAMPLE_RATE: u32 = 48_000;
pub const BLOCK_FRAMES: u32 = 256;
pub const MIDI_QUEUE_CAPACITY: usize = 1024;
const CAPTURE_QUEUE_CAPACITY: usize = 262_144;
const STARTUP_CALLBACK_GRACE: u64 = 2;

#[derive(Debug, Clone, Copy)]
pub enum EngineCommand {
    Play,
    Pause,
    Stop,
    SetBpm(u16),
    SetLoop(bool),
    SetMidiProfile(u8),
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub running: bool,
    pub device: Option<String>,
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub audio_clock_samples: u64,
    pub transport_samples: u64,
    pub bpm: u16,
    pub playing: bool,
    pub loop_enabled: bool,
    pub midi_ports: Vec<String>,
    pub midi_events: u64,
    pub midi_profile: String,
    pub output_peak: f32,
    pub callback_error: bool,
    pub cpu_percent: Option<f32>,
    pub latency_ms: Option<f32>,
}

struct SharedStatus {
    audio_clock: Arc<AtomicU64>,
    transport_samples: Arc<AtomicU64>,
    bpm: Arc<AtomicU64>,
    playing: Arc<AtomicBool>,
    loop_enabled: Arc<AtomicBool>,
    midi_events: Arc<AtomicU64>,
    midi_profile: Arc<AtomicU64>,
    output_peak_bits: Arc<AtomicU64>,
    callback_error: Arc<AtomicBool>,
}

pub struct AudioRuntime {
    stream: cpal::Stream,
    command_tx: SpscProducer<EngineCommand, 32>,
    shared: SharedStatus,
    device: String,
    midi_ports: Vec<String>,
}

impl AudioRuntime {
    pub fn open(
        requested_device: Option<&str>,
        midi_inputs: Vec<(String, SpscConsumer<MidiEvent, MIDI_QUEUE_CAPACITY>)>,
        audio_clock: Arc<AtomicU64>,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = choose_output_device(&host, requested_device)?;
        let device_name = device
            .description()
            .map_err(|e| e.to_string())?
            .name()
            .to_owned();
        let _supported = device
            .supported_output_configs()
            .map_err(|e| e.to_string())?
            .filter(|config| {
                config.channels() == 2
                    && config.min_sample_rate() <= SAMPLE_RATE
                    && config.max_sample_rate() >= SAMPLE_RATE
                    && config.sample_format() == cpal::SampleFormat::F32
            })
            .max_by_key(|config| config.channels())
            .ok_or_else(|| format!("{device_name} no ofrece F32 estéreo a {SAMPLE_RATE} Hz"))?;
        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: SAMPLE_RATE,
            buffer_size: cpal::BufferSize::Fixed(BLOCK_FRAMES),
        };
        let (command_tx, command_rx) = spsc::<EngineCommand, 32>();
        let midi_ports = midi_inputs.iter().map(|(name, _)| name.clone()).collect();
        let transport_samples = Arc::new(AtomicU64::new(0));
        let bpm = Arc::new(AtomicU64::new(122));
        let playing = Arc::new(AtomicBool::new(false));
        let loop_enabled = Arc::new(AtomicBool::new(false));
        let midi_events = Arc::new(AtomicU64::new(0));
        let midi_profile = Arc::new(AtomicU64::new(0));
        let output_peak_bits = Arc::new(AtomicU64::new(0));
        let callback_error = Arc::new(AtomicBool::new(false));
        let mut core = RealtimeCore::new(
            SAMPLE_RATE,
            command_rx,
            midi_inputs
                .into_iter()
                .map(|(_, consumer)| consumer)
                .collect(),
            audio_clock.clone(),
            transport_samples.clone(),
            bpm.clone(),
            playing.clone(),
            loop_enabled.clone(),
            midi_events.clone(),
            midi_profile.clone(),
            output_peak_bits.clone(),
        );
        let error_flag = callback_error.clone();
        let stream = device
            .build_output_stream(
                config,
                move |output: &mut [f32], _| core.render(output),
                move |_| {
                    error_flag.store(true, Ordering::Relaxed);
                },
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            stream,
            command_tx,
            device: device_name,
            midi_ports,
            shared: SharedStatus {
                audio_clock,
                transport_samples,
                bpm,
                playing,
                loop_enabled,
                midi_events,
                midi_profile,
                output_peak_bits,
                callback_error,
            },
        })
    }

    pub fn command(&mut self, command: EngineCommand) -> Result<(), String> {
        self.command_tx
            .try_push(command)
            .map_err(|_| "Cola RT de control llena".to_owned())
    }

    pub fn status(&self) -> EngineStatus {
        let _keep_stream_alive = &self.stream;
        EngineStatus {
            running: true,
            device: Some(self.device.clone()),
            sample_rate_hz: SAMPLE_RATE,
            block_frames: BLOCK_FRAMES,
            audio_clock_samples: self.shared.audio_clock.load(Ordering::Relaxed),
            transport_samples: self.shared.transport_samples.load(Ordering::Relaxed),
            bpm: self.shared.bpm.load(Ordering::Relaxed) as u16,
            playing: self.shared.playing.load(Ordering::Relaxed),
            loop_enabled: self.shared.loop_enabled.load(Ordering::Relaxed),
            midi_ports: self.midi_ports.clone(),
            midi_events: self.shared.midi_events.load(Ordering::Relaxed),
            midi_profile: match self.shared.midi_profile.load(Ordering::Relaxed) {
                1 => "AKAI",
                2 => "NOVATION",
                3 => "HYBRID",
                _ => "SOFTWARE",
            }
            .into(),
            output_peak: f64::from_bits(self.shared.output_peak_bits.load(Ordering::Relaxed))
                as f32,
            callback_error: self.shared.callback_error.load(Ordering::Relaxed),
            cpu_percent: None,
            latency_ms: None,
        }
    }
}

fn choose_output_device(
    host: &cpal::Host,
    requested: Option<&str>,
) -> Result<cpal::Device, String> {
    let devices = host.output_devices().map_err(|e| e.to_string())?;
    let mut minifuse_fallback = None;
    for device in devices {
        let name = device
            .description()
            .map_err(|e| e.to_string())?
            .name()
            .to_owned();
        if let Some(requested) = requested {
            if name.eq_ignore_ascii_case(requested) {
                return Ok(device);
            }
        } else if name.to_lowercase().contains("minifuse 2") {
            if name.to_lowercase().contains("main 1/2") {
                return Ok(device);
            }
            if minifuse_fallback.is_none() {
                minifuse_fallback = Some(device);
            }
        }
    }
    if requested.is_none() {
        return minifuse_fallback.ok_or_else(|| "No se encontró salida MiniFuse 2".into());
    }
    Err(format!(
        "No se encontró salida {}",
        requested.unwrap_or("solicitada")
    ))
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    note: u8,
    channel: u8,
    source_port: u8,
    phase: f32,
    velocity: f32,
}
impl Voice {
    const SILENT: Self = Self {
        active: false,
        note: 0,
        channel: 0,
        source_port: 0,
        phase: 0.0,
        velocity: 0.0,
    };
}

pub struct RealtimeCore {
    sample_rate: f32,
    command_rx: SpscConsumer<EngineCommand, 32>,
    midi_inputs: Vec<SpscConsumer<MidiEvent, MIDI_QUEUE_CAPACITY>>,
    audio_clock: Arc<AtomicU64>,
    transport_samples: Arc<AtomicU64>,
    bpm: Arc<AtomicU64>,
    playing: Arc<AtomicBool>,
    loop_enabled: Arc<AtomicBool>,
    midi_events: Arc<AtomicU64>,
    midi_profile: Arc<AtomicU64>,
    output_peak_bits: Arc<AtomicU64>,
    voices: [Voice; 16],
    click_left: u16,
    block_offset: u32,
}

impl RealtimeCore {
    #[allow(clippy::too_many_arguments)]
    fn new(
        sample_rate: u32,
        command_rx: SpscConsumer<EngineCommand, 32>,
        midi_inputs: Vec<SpscConsumer<MidiEvent, MIDI_QUEUE_CAPACITY>>,
        audio_clock: Arc<AtomicU64>,
        transport_samples: Arc<AtomicU64>,
        bpm: Arc<AtomicU64>,
        playing: Arc<AtomicBool>,
        loop_enabled: Arc<AtomicBool>,
        midi_events: Arc<AtomicU64>,
        midi_profile: Arc<AtomicU64>,
        output_peak_bits: Arc<AtomicU64>,
    ) -> Self {
        Self {
            sample_rate: sample_rate as f32,
            command_rx,
            midi_inputs,
            audio_clock,
            transport_samples,
            bpm,
            playing,
            loop_enabled,
            midi_events,
            midi_profile,
            output_peak_bits,
            voices: [Voice::SILENT; 16],
            click_left: 0,
            block_offset: 0,
        }
    }

    pub fn offline(sample_rate: u32) -> (Self, SpscProducer<EngineCommand, 32>) {
        let (command_tx, command_rx) = spsc();
        let clock = Arc::new(AtomicU64::new(0));
        let samples = Arc::new(AtomicU64::new(0));
        let bpm = Arc::new(AtomicU64::new(122));
        let playing = Arc::new(AtomicBool::new(false));
        let loop_enabled = Arc::new(AtomicBool::new(false));
        let events = Arc::new(AtomicU64::new(0));
        let profile = Arc::new(AtomicU64::new(0));
        let peak = Arc::new(AtomicU64::new(0));
        (
            Self::new(
                sample_rate,
                command_rx,
                Vec::new(),
                clock,
                samples,
                bpm,
                playing,
                loop_enabled,
                events,
                profile,
                peak,
            ),
            command_tx,
        )
    }

    pub fn render(&mut self, interleaved_stereo: &mut [f32]) {
        while let Some(command) = self.command_rx.try_pop() {
            match command {
                EngineCommand::Play => self.playing.store(true, Ordering::Relaxed),
                EngineCommand::Pause => self.playing.store(false, Ordering::Relaxed),
                EngineCommand::Stop => {
                    self.playing.store(false, Ordering::Relaxed);
                    self.transport_samples.store(0, Ordering::Relaxed);
                    self.click_left = 0;
                }
                EngineCommand::SetBpm(value) if (20..=300).contains(&value) => {
                    self.bpm.store(value as u64, Ordering::Relaxed)
                }
                EngineCommand::SetLoop(value) => self.loop_enabled.store(value, Ordering::Relaxed),
                EngineCommand::SetMidiProfile(value) if value <= 3 => {
                    self.midi_profile.store(value as u64, Ordering::Relaxed)
                }
                _ => {}
            }
        }
        let mut pending = [None; 192];
        let mut pending_len = 0;
        for input in &mut self.midi_inputs {
            let mut count = 0;
            while count < 64 && pending_len < pending.len() {
                let Some(event) = input.try_pop() else {
                    break;
                };
                pending[pending_len] = Some(event);
                pending_len += 1;
                count += 1;
            }
        }
        for event in pending.into_iter().flatten() {
            self.apply_midi(event);
        }
        let mut peak = 0.0_f32;
        for frame in interleaved_stereo.chunks_exact_mut(2) {
            let running = self.playing.load(Ordering::Relaxed);
            let position = self.transport_samples.load(Ordering::Relaxed);
            let bpm = self.bpm.load(Ordering::Relaxed).max(20) as u32;
            let beat_frames = (self.sample_rate as u64 * 60 / bpm as u64).max(1);
            if running && position % beat_frames == 0 {
                self.click_left = 120;
            }
            let mut sample = 0.0_f32;
            for voice in &mut self.voices {
                if voice.active {
                    let hz = 440.0 * 2.0_f32.powf((voice.note as f32 - 69.0) / 12.0);
                    voice.phase += std::f32::consts::TAU * hz / self.sample_rate;
                    if voice.phase >= std::f32::consts::TAU {
                        voice.phase -= std::f32::consts::TAU;
                    }
                    sample += voice.phase.sin() * voice.velocity * 0.08;
                }
            }
            if self.click_left > 0 {
                sample += (self.click_left as f32 / 120.0) * 0.12;
                self.click_left -= 1;
            }
            sample = sample.clamp(-0.95, 0.95);
            frame[0] = sample;
            frame[1] = sample;
            peak = peak.max(sample.abs());
            self.audio_clock.fetch_add(1, Ordering::Relaxed);
            if running {
                let next = position.wrapping_add(1);
                let loop_samples = beat_frames.saturating_mul(4);
                self.transport_samples.store(
                    if self.loop_enabled.load(Ordering::Relaxed) && next >= loop_samples {
                        0
                    } else {
                        next
                    },
                    Ordering::Relaxed,
                );
            }
            self.block_offset = (self.block_offset + 1) % BLOCK_FRAMES;
        }
        self.output_peak_bits
            .store((peak as f64).to_bits(), Ordering::Relaxed);
    }

    fn apply_midi(&mut self, event: MidiEvent) {
        match self.midi_profile.load(Ordering::Relaxed) {
            1 if event.source != 1 => return,
            2 if event.source != 2 => return,
            _ => {}
        }
        self.midi_events.fetch_add(1, Ordering::Relaxed);
        let kind = event.status & 0xf0;
        if kind == 0x90 && event.data2 > 0 {
            if let Some(voice) = self.voices.iter_mut().find(|voice| !voice.active) {
                *voice = Voice {
                    active: true,
                    note: event.data1,
                    channel: event.channel,
                    source_port: event.source_port,
                    phase: 0.0,
                    velocity: event.data2 as f32 / 127.0,
                };
            }
        } else if kind == 0x80 || (kind == 0x90 && event.data2 == 0) {
            if let Some(voice) = self.voices.iter_mut().find(|voice| {
                voice.active
                    && voice.note == event.data1
                    && voice.channel == event.channel
                    && voice.source_port == event.source_port
            }) {
                voice.active = false;
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CaptureResult {
    pub path: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub captured_frames: u64,
    pub dropped_samples: u64,
    pub callback_error: bool,
    pub device_lost: bool,
    pub startup_xruns: u64,
    pub recoverable_xruns: u64,
    pub result: String,
}

pub struct CaptureSession {
    stream: Option<cpal::Stream>,
    stop: Arc<AtomicBool>,
    dropped_samples: Arc<AtomicU64>,
    callback_error: Arc<AtomicBool>,
    device_lost: Arc<AtomicBool>,
    startup_xruns: Arc<AtomicU64>,
    recoverable_xruns: Arc<AtomicU64>,
    path: PathBuf,
    writer: Option<JoinHandle<Result<u64, String>>>,
}

impl CaptureSession {
    pub fn path(&self) -> String {
        self.path.display().to_string()
    }

    pub fn start(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let host = cpal::default_host();
        let device = host
            .input_devices()
            .map_err(|e| e.to_string())?
            .find(|device| {
                device
                    .description()
                    .map(|d| {
                        d.name().to_lowercase().contains("minifuse 2")
                            && d.name().to_lowercase().contains("input 1/2")
                    })
                    .unwrap_or(false)
            })
            .ok_or("No se encontró Input 1/2 del MiniFuse 2")?;
        let _supported = device
            .supported_input_configs()
            .map_err(|e| e.to_string())?
            .find(|config| {
                config.channels() == 2
                    && config.sample_format() == cpal::SampleFormat::F32
                    && config.min_sample_rate() <= SAMPLE_RATE
                    && config.max_sample_rate() >= SAMPLE_RATE
            })
            .ok_or("Input 1/2 no ofrece F32 estéreo a 48 kHz")?;
        let channels = 2u16;
        let config = cpal::StreamConfig {
            channels,
            sample_rate: SAMPLE_RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let (mut producer, consumer) = spsc::<f32, CAPTURE_QUEUE_CAPACITY>();
        let stop = Arc::new(AtomicBool::new(false));
        let dropped_samples = Arc::new(AtomicU64::new(0));
        let callback_error = Arc::new(AtomicBool::new(false));
        let device_lost = Arc::new(AtomicBool::new(false));
        let callback_count = Arc::new(AtomicU64::new(0));
        let startup_xruns = Arc::new(AtomicU64::new(0));
        let recoverable_xruns = Arc::new(AtomicU64::new(0));
        let writer_path = path.clone();
        let writer_stop = stop.clone();
        let writer = thread::Builder::new()
            .name("nexus-wav-writer".into())
            .spawn(move || {
                write_wav_thread(writer_path, consumer, writer_stop, SAMPLE_RATE, channels)
            })
            .map_err(|e| e.to_string())?;
        let dropped = dropped_samples.clone();
        let errors = callback_error.clone();
        let lost = device_lost.clone();
        let callback_count_for_data = callback_count.clone();
        let callback_count_for_error = callback_count.clone();
        let startup = startup_xruns.clone();
        let recoverable = recoverable_xruns.clone();
        let stream = match device.build_input_stream(
            config,
            move |data: &[f32], _| {
                callback_count_for_data.fetch_add(1, Ordering::Relaxed);
                for sample in data {
                    if producer.try_push(*sample).is_err() {
                        dropped.fetch_add(1, Ordering::Relaxed);
                    }
                }
            },
            move |error| {
                let message = error.to_string();
                if is_buffer_xrun(&message) {
                    if callback_count_for_error.load(Ordering::Relaxed) <= STARTUP_CALLBACK_GRACE {
                        startup.fetch_add(1, Ordering::Relaxed);
                    } else {
                        recoverable.fetch_add(1, Ordering::Relaxed);
                    }
                } else {
                    errors.store(true, Ordering::Relaxed);
                    lost.store(true, Ordering::Relaxed);
                }
            },
            None,
        ) {
            Ok(stream) => stream,
            Err(error) => {
                stop.store(true, Ordering::Release);
                let _ = writer.join();
                return Err(error.to_string());
            }
        };
        if let Err(error) = stream.play() {
            stop.store(true, Ordering::Release);
            drop(stream);
            let _ = writer.join();
            return Err(error.to_string());
        }
        Ok(Self {
            stream: Some(stream),
            stop,
            dropped_samples,
            callback_error,
            device_lost,
            startup_xruns,
            recoverable_xruns,
            path,
            writer: Some(writer),
        })
    }

    pub fn stop(mut self) -> Result<CaptureResult, String> {
        drop(self.stream.take());
        self.stop.store(true, Ordering::Release);
        let captured_frames = self
            .writer
            .take()
            .ok_or("Escritor WAV ausente")?
            .join()
            .map_err(|_| "Falló el hilo escritor WAV")??;
        let dropped_samples = self.dropped_samples.load(Ordering::Relaxed);
        let callback_error = self.callback_error.load(Ordering::Relaxed);
        let device_lost = self.device_lost.load(Ordering::Relaxed);
        let startup_xruns = self.startup_xruns.load(Ordering::Relaxed);
        let recoverable_xruns = self.recoverable_xruns.load(Ordering::Relaxed);
        let result = capture_status(
            captured_frames,
            dropped_samples,
            recoverable_xruns,
            device_lost,
        );
        Ok(CaptureResult {
            path: self.path.display().to_string(),
            sample_rate_hz: SAMPLE_RATE,
            channels: 2,
            captured_frames,
            dropped_samples,
            callback_error,
            device_lost,
            startup_xruns,
            recoverable_xruns,
            result: result.into(),
        })
    }
}

fn is_buffer_xrun(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    message.contains("underrun") || message.contains("overrun") || message.contains("buffer xrun")
}

fn capture_status(
    captured_frames: u64,
    dropped_samples: u64,
    xruns: u64,
    device_lost: bool,
) -> &'static str {
    if captured_frames == 0 || device_lost {
        "fallo"
    } else if dropped_samples > 0 || xruns > 0 {
        "ok_con_discontinuidades"
    } else {
        "ok"
    }
}

fn write_wav_thread<const N: usize>(
    path: PathBuf,
    mut consumer: SpscConsumer<f32, N>,
    stop: Arc<AtomicBool>,
    rate: u32,
    channels: u16,
) -> Result<u64, String> {
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(&[0; 44]).map_err(|e| e.to_string())?;
    let mut chunk = [0_i16; 4096];
    let mut bytes = [0_u8; 8192];
    let mut captured = 0_u64;
    loop {
        let mut len = 0;
        while len < chunk.len() {
            match consumer.try_pop() {
                Some(sample) => {
                    chunk[len] = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                    len += 1;
                }
                None => break,
            }
        }
        if len > 0 {
            for (index, sample) in chunk[..len].iter().enumerate() {
                bytes[index * 2..index * 2 + 2].copy_from_slice(&sample.to_le_bytes());
            }
            file.write_all(&bytes[..len * 2])
                .map_err(|e| e.to_string())?;
            captured += len as u64;
        } else if stop.load(Ordering::Acquire) {
            break;
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }
    let data_bytes = captured.saturating_mul(2).min(u32::MAX as u64 - 36) as u32;
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    file.write_all(b"RIFF")
        .and_then(|_| file.write_all(&(36 + data_bytes).to_le_bytes()))
        .and_then(|_| file.write_all(b"WAVEfmt "))
        .and_then(|_| file.write_all(&16u32.to_le_bytes()))
        .and_then(|_| file.write_all(&1u16.to_le_bytes()))
        .and_then(|_| file.write_all(&channels.to_le_bytes()))
        .and_then(|_| file.write_all(&rate.to_le_bytes()))
        .and_then(|_| file.write_all(&(rate * channels as u32 * 2).to_le_bytes()))
        .and_then(|_| file.write_all(&(channels * 2).to_le_bytes()))
        .and_then(|_| file.write_all(&16u16.to_le_bytes()))
        .and_then(|_| file.write_all(b"data"))
        .and_then(|_| file.write_all(&data_bytes.to_le_bytes()))
        .map_err(|e| e.to_string())?;
    Ok(captured / channels as u64)
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        drop(self.stream.take());
        self.stop.store(true, Ordering::Release);
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_clock_advances_per_frame_and_transport_stops() {
        let (mut core, mut control) = RealtimeCore::offline(48_000);
        control.try_push(EngineCommand::Play).unwrap();
        let mut block = [0.0; 512];
        core.render(&mut block);
        assert_eq!(core.audio_clock.load(Ordering::Relaxed), 256);
        assert_eq!(core.transport_samples.load(Ordering::Relaxed), 256);
        control.try_push(EngineCommand::Stop).unwrap();
        core.render(&mut block[..2]);
        assert_eq!(core.audio_clock.load(Ordering::Relaxed), 257);
        assert_eq!(core.transport_samples.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn startup_xrun_is_ignored_but_runtime_xrun_is_reported() {
        assert_eq!(capture_status(512, 0, 0, false), "ok");
        assert_eq!(capture_status(512, 0, 1, false), "ok_con_discontinuidades");
    }

    #[test]
    fn capture_fails_only_without_frames_or_after_device_loss() {
        assert_eq!(capture_status(0, 0, 0, false), "fallo");
        assert_eq!(capture_status(512, 0, 0, true), "fallo");
        assert_eq!(capture_status(512, 16, 0, false), "ok_con_discontinuidades");
    }

    #[test]
    fn offline_render_is_deterministic() {
        fn render_once() -> Vec<f32> {
            let (mut core, mut control) = RealtimeCore::offline(48_000);
            control.try_push(EngineCommand::Play).unwrap();
            let mut output = vec![0.0; 2048];
            core.render(&mut output);
            output
        }
        assert_eq!(render_once(), render_once());
    }

    #[test]
    fn wav_writer_closes_a_pcm16_stereo_header() {
        let path = std::env::temp_dir().join(format!(
            "nexus-f0-wav-{}-{}.wav",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (mut producer, consumer) = spsc::<f32, 16>();
        for sample in [0.0, 0.5, -0.5, 1.0] {
            producer.try_push(sample).unwrap();
        }
        let stop = Arc::new(AtomicBool::new(true));
        let frames = write_wav_thread(path.clone(), consumer, stop, 48_000, 2).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(frames, 2);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 2);
        assert_eq!(
            u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
            48_000
        );
        assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 16);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn midi_profile_filters_by_controller_family() {
        let (mut core, _control) = RealtimeCore::offline(48_000);
        let event = MidiEvent {
            sample_position: 0,
            status: 0x90,
            channel: 0,
            data1: 60,
            data2: 100,
            source: 2,
            source_port: 0,
        };
        core.midi_profile.store(1, Ordering::Relaxed);
        core.apply_midi(event);
        assert!(core.voices.iter().all(|voice| !voice.active));
        core.midi_profile.store(2, Ordering::Relaxed);
        core.apply_midi(event);
        assert!(core.voices.iter().any(|voice| voice.active));
    }
}

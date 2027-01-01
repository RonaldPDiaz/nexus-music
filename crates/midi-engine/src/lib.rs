use contracts::{spsc, MidiEvent, SpscConsumer};
use midir::{Ignore, MidiInput, MidiInputConnection};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

pub const MIDI_QUEUE_CAPACITY: usize = 1024;

pub struct MidiRuntime {
    connections: Vec<MidiInputConnection<()>>,
    consumers: Vec<(String, SpscConsumer<MidiEvent, MIDI_QUEUE_CAPACITY>)>,
    ports: Vec<String>,
    event_count: Arc<AtomicU64>,
    dropped_count: Arc<AtomicU64>,
}

impl MidiRuntime {
    pub fn connect_detected(audio_clock: Arc<AtomicU64>) -> Result<Self, String> {
        let mut enumerator = MidiInput::new("nexus-f0-enumerate").map_err(|e| e.to_string())?;
        enumerator.ignore(Ignore::None);
        let available = enumerator
            .ports()
            .into_iter()
            .filter_map(|port| enumerator.port_name(&port).ok())
            .filter(|name| is_supported_controller(name))
            .collect::<Vec<_>>();
        drop(enumerator);

        let mut connections = Vec::new();
        let mut consumers = Vec::new();
        let mut ports = Vec::new();
        let event_count = Arc::new(AtomicU64::new(0));
        let dropped_count = Arc::new(AtomicU64::new(0));
        for (port_index, name) in available.into_iter().enumerate() {
            let mut input = MidiInput::new("nexus-f0-controller").map_err(|e| e.to_string())?;
            input.ignore(Ignore::None);
            let port = input
                .ports()
                .into_iter()
                .find(|port| input.port_name(port).ok().as_deref() == Some(name.as_str()));
            let Some(port) = port else {
                continue;
            };
            let (mut producer, consumer) = spsc::<MidiEvent, MIDI_QUEUE_CAPACITY>();
            let clock = audio_clock.clone();
            let event_counter = event_count.clone();
            let dropped_counter = dropped_count.clone();
            let source = controller_source(&name);
            let source_port = port_index as u8;
            let connection = input
                .connect(
                    &port,
                    "nexus-f0-input",
                    move |_timestamp, bytes, _| {
                        if let Some(event) = translate_message_from(
                            bytes,
                            clock.load(Ordering::Relaxed),
                            source,
                            source_port,
                        ) {
                            event_counter.fetch_add(1, Ordering::Relaxed);
                            if producer.try_push(event).is_err() {
                                dropped_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    },
                    (),
                )
                .map_err(|error| format!("No se pudo conectar {name}: {error}"))?;
            connections.push(connection);
            consumers.push((name.clone(), consumer));
            ports.push(name);
        }
        Ok(Self {
            connections,
            consumers,
            ports,
            event_count,
            dropped_count,
        })
    }

    pub fn take_consumers(
        &mut self,
    ) -> Vec<(String, SpscConsumer<MidiEvent, MIDI_QUEUE_CAPACITY>)> {
        std::mem::take(&mut self.consumers)
    }

    pub fn ports(&self) -> &[String] {
        &self.ports
    }
    pub fn connected(&self) -> usize {
        self.connections.len()
    }
    pub fn event_count(&self) -> u64 {
        self.event_count.load(Ordering::Relaxed)
    }
    pub fn dropped_count(&self) -> u64 {
        self.dropped_count.load(Ordering::Relaxed)
    }
}

pub fn is_supported_controller(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("mpc studio")
        || lower.contains("mpk mini")
        || lower.contains("lkmk3 midi")
        || lower.contains("launchkey 49")
}

pub fn translate_message(bytes: &[u8], sample_position: u64) -> Option<MidiEvent> {
    translate_message_from(bytes, sample_position, 0, 0)
}

fn translate_message_from(
    bytes: &[u8],
    sample_position: u64,
    source: u8,
    source_port: u8,
) -> Option<MidiEvent> {
    let status = *bytes.first()?;
    if !(0x80..=0xef).contains(&status) {
        return None;
    }
    let kind = status & 0xf0;
    let required = if kind == 0xc0 || kind == 0xd0 { 2 } else { 3 };
    if bytes.len() < required {
        return None;
    }
    Some(MidiEvent {
        sample_position,
        status: kind,
        channel: status & 0x0f,
        data1: bytes[1] & 0x7f,
        data2: if required == 3 { bytes[2] & 0x7f } else { 0 },
        source,
        source_port,
    })
}

fn controller_source(name: &str) -> u8 {
    let lower = name.to_lowercase();
    if lower.contains("mpc studio") || lower.contains("mpk mini") {
        1
    } else if lower.contains("lkmk3 midi") || lower.contains("launchkey 49") {
        2
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_note_on_and_note_off_with_sample_anchor() {
        let on = translate_message(&[0x92, 60, 100], 48_256).unwrap();
        assert_eq!(
            on,
            MidiEvent {
                sample_position: 48_256,
                status: 0x90,
                channel: 2,
                data1: 60,
                data2: 100,
                source: 0,
                source_port: 0,
            }
        );
        let off = translate_message(&[0x82, 60, 0], 48_512).unwrap();
        assert_eq!(off.status, 0x80);
        assert_eq!(off.sample_position, 48_512);
    }

    #[test]
    fn recognizes_controller_aliases() {
        assert!(is_supported_controller("MPC Studio 2 MIDI"));
        assert!(is_supported_controller("MPK mini 3"));
        assert!(is_supported_controller("MIDIIN2 (LKMK3 MIDI)"));
        assert!(!is_supported_controller("Microsoft GS Wavetable Synth"));
    }

    #[test]
    fn ignores_malformed_and_system_messages() {
        assert!(translate_message(&[0x90, 60], 0).is_none());
        assert!(translate_message(&[0xf8], 0).is_none());
    }
}

use serde::{Deserialize, Serialize};
use std::{
    cell::UnsafeCell,
    mem::MaybeUninit,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiEvent {
    pub sample_position: u64,
    pub status: u8,
    pub channel: u8,
    pub data1: u8,
    pub data2: u8,
    pub source: u8,
    pub source_port: u8,
}

struct SpscInner<T: Copy, const N: usize> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    write: AtomicUsize,
    read: AtomicUsize,
}

// The producer and consumer own disjoint slots, published with release/acquire indexes.
unsafe impl<T: Copy + Send, const N: usize> Send for SpscInner<T, N> {}
unsafe impl<T: Copy + Send, const N: usize> Sync for SpscInner<T, N> {}

pub struct SpscProducer<T: Copy, const N: usize>(Arc<SpscInner<T, N>>);
pub struct SpscConsumer<T: Copy, const N: usize>(Arc<SpscInner<T, N>>);

pub fn spsc<T: Copy, const N: usize>() -> (SpscProducer<T, N>, SpscConsumer<T, N>) {
    assert!(N > 0, "SPSC capacity must be positive");
    let slots = (0..N)
        .map(|_| UnsafeCell::new(MaybeUninit::uninit()))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let inner = Arc::new(SpscInner {
        slots,
        write: AtomicUsize::new(0),
        read: AtomicUsize::new(0),
    });
    (SpscProducer(inner.clone()), SpscConsumer(inner))
}

impl<T: Copy, const N: usize> SpscProducer<T, N> {
    pub fn try_push(&mut self, value: T) -> Result<(), T> {
        let write = self.0.write.load(Ordering::Relaxed);
        let read = self.0.read.load(Ordering::Acquire);
        if write.wrapping_sub(read) >= N {
            return Err(value);
        }
        // SAFETY: only the producer writes this unpublished slot.
        unsafe {
            (*self.0.slots[write % N].get()).write(value);
        }
        self.0.write.store(write.wrapping_add(1), Ordering::Release);
        Ok(())
    }
}

impl<T: Copy, const N: usize> SpscConsumer<T, N> {
    pub fn try_pop(&mut self) -> Option<T> {
        let read = self.0.read.load(Ordering::Relaxed);
        let write = self.0.write.load(Ordering::Acquire);
        if read == write {
            return None;
        }
        // SAFETY: acquire observes the producer's initialized slot; only the consumer reads it.
        let value = unsafe { (*self.0.slots[read % N].get()).assume_init_read() };
        self.0.read.store(read.wrapping_add(1), Ordering::Release);
        Some(value)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub name: String,
    pub direction: Direction,
    pub manufacturer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioDevice {
    pub host: String,
    pub name: String,
    pub input_channels: u16,
    pub output_channels: u16,
    pub input_rate_ranges_hz: Vec<RateRange>,
    pub output_rate_ranges_hz: Vec<RateRange>,
    pub default_block_frames: Option<u32>,
    pub default_sample_rate_hz: Option<u32>,
    pub default_sample_format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RateRange {
    pub min_hz: u32,
    pub max_hz: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortClass {
    Audio,
    Midi,
    Modulation,
    Automation,
    AiEvent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cardinality {
    One,
    Many,
    ExplicitMix,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateFrequency {
    PerSample,
    PerBlock,
    OnChange,
    Event,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeDomain {
    Samples,
    MusicalTicks,
    MonotonicNanoseconds,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortDescriptor {
    pub id: String,
    pub direction: Direction,
    pub class: PortClass,
    pub value_type: String,
    pub unit: String,
    pub cardinality: Cardinality,
    pub update_frequency: UpdateFrequency,
    pub time_domain: TimeDomain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortData {
    pub port_id: String,
    pub position_samples: Option<String>,
    pub monotonic_ns: Option<String>,
    pub bytes: Vec<u8>,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Project,
    Audio,
    Midi,
    Dsp,
    Graph,
    Sequencer,
    Plugin,
    Sampling,
    Recording,
    Mixing,
    Video,
    Spatial,
    Ai,
    Script,
    Build,
    GameAudio,
    Export,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorRecord {
    pub code: String,
    pub engine: Engine,
    pub severity: Severity,
    pub object_id: Option<String>,
    pub revision: Option<String>,
    pub instant_utc: String,
    pub cause: String,
    pub recoverable_action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    Ok,
    Fallo,
    Pendiente,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub date_utc: String,
    pub command: String,
    pub device: Option<String>,
    pub result: EvidenceStatus,
    pub path: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProbeError {
    pub code: String,
    pub message: String,
    pub recoverable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_round_trip() {
        let p = Port {
            name: "MIDI In".into(),
            direction: Direction::Input,
            manufacturer: None,
        };
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Port>(&json).unwrap(), p);
        let data = PortData {
            port_id: "out.main".into(),
            position_samples: Some("96".into()),
            monotonic_ns: None,
            bytes: vec![0x90, 60, 100],
            values: vec![],
        };
        let encoded = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<PortData>(&encoded).unwrap(), data);
    }

    #[test]
    fn spsc_is_bounded_and_preserves_order() {
        let (mut producer, mut consumer) = spsc::<u32, 2>();
        assert_eq!(producer.try_push(10), Ok(()));
        assert_eq!(producer.try_push(20), Ok(()));
        assert_eq!(producer.try_push(30), Err(30));
        assert_eq!(consumer.try_pop(), Some(10));
        assert_eq!(producer.try_push(30), Ok(()));
        assert_eq!(consumer.try_pop(), Some(20));
        assert_eq!(consumer.try_pop(), Some(30));
        assert_eq!(consumer.try_pop(), None);
    }

    #[test]
    fn spsc_transfers_between_two_threads_without_reordering() {
        let (mut producer, mut consumer) = spsc::<u64, 32>();
        let writer = std::thread::spawn(move || {
            for value in 0..20_000_u64 {
                let mut pending = value;
                loop {
                    match producer.try_push(pending) {
                        Ok(()) => break,
                        Err(value) => {
                            pending = value;
                            std::hint::spin_loop();
                        }
                    }
                }
            }
        });
        for expected in 0..20_000_u64 {
            loop {
                if let Some(value) = consumer.try_pop() {
                    assert_eq!(value, expected);
                    break;
                }
                std::hint::spin_loop();
            }
        }
        writer.join().unwrap();
    }
}

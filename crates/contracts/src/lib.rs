use serde::{Deserialize, Serialize};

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
}

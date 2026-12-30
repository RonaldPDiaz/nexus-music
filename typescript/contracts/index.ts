export type Direction = "input" | "output";
export interface Port { name: string; direction: Direction; manufacturer: string | null }
export interface RateRange { min_hz: number; max_hz: number }
export interface AudioDevice { host: string; name: string; input_channels: number; output_channels: number; input_rate_ranges_hz: RateRange[]; output_rate_ranges_hz: RateRange[]; default_block_frames: number | null; default_sample_rate_hz: number | null; default_sample_format: string | null }
export type PortClass = "audio" | "midi" | "modulation" | "automation" | "ai_event";
export type Cardinality = "one" | "many" | "explicit_mix";
export type UpdateFrequency = "per_sample" | "per_block" | "on_change" | "event";
export type TimeDomain = "samples" | "musical_ticks" | "monotonic_nanoseconds" | "none";
export interface PortDescriptor { id: string; direction: Direction; class: PortClass; value_type: string; unit: string; cardinality: Cardinality; update_frequency: UpdateFrequency; time_domain: TimeDomain }
export interface PortData { port_id: string; position_samples: string | null; monotonic_ns: string | null; bytes: number[]; values: number[] }
export type Engine = "project" | "audio" | "midi" | "dsp" | "graph" | "sequencer" | "plugin" | "sampling" | "recording" | "mixing" | "video" | "spatial" | "ai" | "script" | "build" | "game_audio" | "export";
export type Severity = "info" | "warning" | "error" | "critical";
export interface ErrorRecord { code: string; engine: Engine; severity: Severity; object_id: string | null; revision: string | null; instant_utc: string; cause: string; recoverable_action: string | null }
export type EvidenceStatus = "ok" | "fallo" | "pendiente";
export interface EvidenceRecord { date_utc: string; command: string; device: string | null; result: EvidenceStatus; path: string; reason: string | null }
export interface ProbeError { code: string; message: string; recoverable: boolean }

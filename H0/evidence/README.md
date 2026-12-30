# H0 evidence format

Runtime evidence is written under `H0/evidence/YYYY-MM-DD/` as JSON files. Each record includes UTC date, OS and version, Rust version, CPAL and midir versions, executable name and SHA-256, repository commit, command, device, result, and command-specific data. Relative WAV and MIDI event paths are written beside the dated JSON records. MIDI event captures are NDJSON as requested by the CLI. Failed or unavailable measurements must state a reason and must not contain fabricated numeric results.

`nexus-probe report --dir H0/evidence` consolidates the latest record for each subcommand.

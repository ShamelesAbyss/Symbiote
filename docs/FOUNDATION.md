# Foundation engineering audit

Audited against the merged v0.21.0 Foundation checkpoint `c45f7df` and the follow-up on this branch. This is a source and build review, not a security certification or a biological claim.

## Code and data boundaries

| Module | Source review and consequence |
| --- | --- |
| `main`, `terminal_session` | Input, rendering, and timing orchestration; alternate screen, raw input, mouse capture, and cursor are restored by a session guard, including partial setup failure. |
| `observer`, `render` | Presentation-only camera, pause and cadence controls separated from simulation data. Renderer shares camera bounds and reads world state; event drawing borrows strings instead of rebuilding them. |
| `app`, `persistence`, `memory` | App composes world subsystems; bounded legacy decode checks schema and structural input. Unreadable world files enter a protected non-saving session. Event and note tails are bounded. Legacy writer is not atomic and does not preserve every transient field, so transactions and migrations remain Chronicle gates. |
| `particle`, `sim` | Six active tribes and eight persisted slots are deliberately distinct. Rule statistics and mutation use active slots; guards prevent invalid inputs reaching selected write paths. Baseline neighbor scans remain all-pairs pending measurements. |
| `cluster`, `species` | Cluster ID matching prevents reuse within a census; overrides apply locally, not to a species globally. Merge/split notifications still derive from heuristics, not explicit parentage. |
| `automata`, `smarticles` | Cellular substrate validates flat-grid indexing; finite writes and signals are guarded. Seeded Smarticle role interactions influence existing substrate and particle dynamics. Legacy spontaneous birth feedback remains disabled. |
| `field`, `pattern` | Pattern signatures and accumulated local fields are heuristics; nonfinite reinforcement is rejected. Buffer reuse and parameterized bounds are future work. |
| `life` | CPU B3/S23 lattice has a fixed-size buffer, pattern samples and imprint feeds. Tests and bounds should be extended again when Chronicle makes it an importable saved field. |
| `density`, `ecology`, `tree` | Density ratios and local zones feed ecological pressure; tree classification and growth policy remain distinct. No resource conservation claim was made. |

## Dependencies and gates

Runtime remains Rust-native: `crossterm` supplies terminal modes and events; `ratatui` renders; `rand` supplies seeded and session randomness; `serde` and `serde_json` encode legacy state; `anyhow` carries application diagnostics. No runtime dependency or lockfile changes. Reproducible continuation is not claimed merely because some randomness is seeded.

GitHub Actions runs formatting, Clippy, all Rust tests, and optimized builds on Windows and Linux. The Linux job additionally exercises the real terminal executable with a disposable valid/corrupt save directory; it never touches a user's world. Strict lint debt remains visible. No timing, Windows interactive, Termux or long-duration memory claims.

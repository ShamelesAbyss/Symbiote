# Operation Cambrian Ascension | engineering ledger

## I · Foundation (complete)

Baseline reconciled 2026-12-11: `b4b937770f8a18091d2172aaba77fc37dd0ccb21` on `main`, package 0.21.0. Rust 1.100.1 x86-64 Linux: formatting and compilation passed; baseline had zero explicit tests. Strict Clippy exited 101 with inherited diagnostics. The new Linux/Windows workflow runs formatting, Clippy, locked tests and optimized compilation, and checks memorial byte parity and original branding.

This Foundation checkpoint reconciles six active tribes with eight persisted rule slots (reserved slots stay intact for existing saves), prevents reuse of a prior cluster identity across multiple current clusters, scopes local archetype overrides to a particle's cluster, and makes terminal cleanup exception-safe. Event history is bounded on load and rendering no longer copies event strings. Smarticle documentation names its existing integration. Predator-balance and harvester-bloom controls remain off: `396e88372ae0f908105b6fafebd65d7bdef321fc` explicitly disabled them; local trophic mechanics remain in place.

Integrated checkpoint: five Linux regression tests passed; optimized build passed. A separate Linux PTY test of the runtime patch launched the real terminal app, resized it, quit with `q`, and verified restored terminal flags and mouse/screen/cursor modes. Neither establishes Windows interactive behavior. No throughput benchmark has been run, and no release has been published.

Follow-up: bounded legacy decode separates missing from invalid archives. A rejected archive starts a visibly non-saving session, preserving the rejected file and schema. Validate cadence, checked grid dimensions, particle cap and finite values at load; malformed grids, nonfinite deposits and field reinforcement are guarded. Linux exact integrated tree: ten regression tests, formatting and optimized compilation passed. Real Linux PTY test verified save/resume and unchanged corrupt bytes on normal exit. No Windows interactive test or deterministic replay yet.\n\nRemaining Foundation gates: exact-commit Windows/Linux CI and broader review of counter, event and allocation boundaries. The terminal app, renderer, and new legacy decode module have separate boundaries; simulation state is not yet a standalone engine. Strict lint debt is not waived for release. Deterministic archives and atomic persistence remain Chronicle work, not claimed here.

## First CI failures and correction

Linux and Windows both stopped in Clippy before tests: it denied two identical always-false conditions in legacy experimental birth branches and the approximate TAU literal in orbit motion. Replaced the former with two named, disabled feature constants and the latter with Rust’s standard constant; did not relax the workflow. Linux Clippy now exits successfully with 92 warnings still visible; formatting, ten tests, optimized build, and both real terminal smoke checks passed. Exact Windows/Linux CI is the next gate.

## Dependency order

1. Foundation: correctness, terminal safety, architecture, tests.
2. Chronicle: durable archives, migrations, complete state, reproducible replay and lineage.
3. Velocity: benchmark identical seeded workloads, then validate optimizations against the CPU reference.
4. Morphogenesis: optional inherited physical bodies and functional structures.
5. Symbiosis: local ecological interactions with explicit measured costs and resource flows.
6. Cathedral Life: measurable higher-order morphology and reproducible lineage evidence.
7. Gaia: configurable environmental fields and ecological negative space.
8. Observatory: enhanced Rust/Ratatui interface, inspection and accessibility.
9. Multiverse: headless replicated experiments, sweeps and machine-readable metrics.
10. Ascension: cross-platform release certification; no release without checked binaries, checksums, notes and memorial parity.

### Foundation closure candidate

The follow-up separates observer controls from World/App coordination, bounds persisted note tails, adds pre-/post-step numeric recovery tests, and runs a real Linux terminal smoke test in CI. See [the module and dependency audit](FOUNDATION.md). The exact candidate passed push and PR CI on Windows and Linux: 16 tests, formatting, Clippy and optimized builds. Linux also passed the terminal integration. Merged as `9ac16bc2dbcf5dda5ba15dff2c0f50e356eea677`. Strict lint remains a release gate, not a claim for this checkpoint. Chronicle is next: versioned archives and transaction/replay evidence, not a rebrand or release.

## II · Chronicle (complete)

Start from `9ac16bc`. Current saves keep the legacy pair untouched when invalid, but legacy writes are not crash-recoverable and reconstruct three transient fields. The first Chronicle slice must add independently validated generations and a version discriminator, preserve legacy worlds without overwriting them during migration, and cover full field snapshots in tests. Continue with seeded replay, named archives/export and stable organism identity after that storage baseline works. No release or reproducibility claim until the tests establish it.

### Chronicle checkpoint 1 · format, recovery, and seeded replay

- New version-2 JSON archives include the original world data plus PatternField cells/configuration, both Axiom Lattice buffers/history, and all Smarticle rules. Older v1 data is read only when no new generation exists; the legacy state and marker are not overwritten. Unknown versions fail closed.
- A complete generation is validated and synced before publication; the current and previous generations are retained. If the newest save is corrupt, the prior valid save can be opened in a save-protected session; no automatic overwrite. The filesystem must support local hard links. Directory syncing is explicitly applied on Unix; this is not a power-loss guarantee for every Windows/filesystem combination.
- Linux tests cover 52 additional steps of save/resume equivalence for one test seed, matching initial states for equal seeds, and reconstruction of missing legacy fields. This does not certify cross-platform bitwise replay or very long simulations.
- Named archives, export/import, stable organism IDs, and explicit life-event ancestry remain in scope for later Chronicle checkpoints. No release.
\n### Chronicle checkpoint 2 · named archive commands\n\nThe Windows/Linux binary now exposes `archive list`, `archive save NAME`, `archive open NAME`, `archive import NAME SOURCE`, `archive export NAME DESTINATION` and read-only `--seed U64`. A named or seeded session never replaces the default world. Validated imports and exports refuse existing destinations; labelling is restricted to bounded lowercase ASCII names. Local Linux: 33 tests and real terminal save, export, no-overwrite, re-import and protected restore passed. No release.\n

### Chronicle closure candidate · measured histories

The active world assigns stable particle IDs within each world history. Older snapshots without an identity register existing particles as adopted, without claiming birth time or parents. Recorded births, observed genome changes in offspring, recombination (parents survive), and selection deaths have explicit entity IDs. Colony division/merger events are a separate census of actual overlapping surviving member IDs, with a two-member and 25%-of-each-side evidence threshold. Species extinction events record the existing explicit active-to-extinct transition, which is a model status, not proof of biological extinction. No count-only or spatial-proximity lineage is asserted. Histories retain bounded tails and expose dropped-event counts. Manual world reset begins a new history.

Use `symbiote archive history [NAME]` for JSON history of the current or named snapshot. Seeded and named viewing sessions are non-saving. Linux local closure candidate: 42 Rust tests, Clippy, optimized build, and full terminal smoke including archive round-trip, overwrite refusal and history output. Cross-platform CI must pass before Chronicle is counted complete.

## III · Velocity (in progress)

Chronicle passed Windows and Linux for `7c5a049` (42 tests), merged as `46fae0b313bc83094e6ca58ffa26700e22f7eade`. Start profiling from that CPU reference before changing production dynamics. See [Velocity benchmark](VELOCITY.md) for commands, host and results.

### Velocity closure candidate

The CPU spatial grid plus independent frame/step pacing passed 48 local tests and real Linux terminal smoke. At a fixed 1,760-particle seed and 80-step workload, the paired median moved from 39.231 to 94.759 ticks/s with matching state fingerprints. The brute-force CPU reference is retained. [Method, results and caveats](VELOCITY.md). Await exact Windows/Linux CI before declaring this milestone complete.

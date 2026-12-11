# Operation Cambrian Ascension | engineering ledger

## I · Foundation (in progress)

Baseline reconciled 2026-12-11: `b4b937770f8a18091d2172aaba77fc37dd0ccb21` on `main`, package 0.21.0. Rust 1.100.1 x86-64 Linux: formatting and compilation passed; baseline had zero explicit tests. Strict Clippy exited 101 with inherited diagnostics. The new Linux/Windows workflow runs formatting, Clippy, locked tests and optimized compilation, and checks memorial byte parity and original branding.

This Foundation checkpoint reconciles six active tribes with eight persisted rule slots (reserved slots stay intact for existing saves), prevents reuse of a prior cluster identity across multiple current clusters, scopes local archetype overrides to a particle's cluster, and makes terminal cleanup exception-safe. Event history is bounded on load and rendering no longer copies event strings. Smarticle documentation names its existing integration. Predator-balance and harvester-bloom controls remain off: `396e88372ae0f908105b6fafebd65d7bdef321fc` explicitly disabled them; local trophic mechanics remain in place.

Integrated checkpoint: five Linux regression tests passed; optimized build passed. A separate Linux PTY test of the runtime patch launched the real terminal app, resized it, quit with `q`, and verified restored terminal flags and mouse/screen/cursor modes. Neither establishes Windows interactive behavior. No throughput benchmark has been run, and no release has been published.

Remaining Foundation gates: integrated exact-commit Windows/Linux CI; broader invalid-state and numerical regression coverage; fuller audit of simulation/persistence boundaries and bounded histories. Strict lint debt is not waived for release. Deterministic archives and atomic persistence remain Chronicle work, not claimed here.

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

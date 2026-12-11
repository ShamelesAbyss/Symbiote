# Symbiote / Architecture and repository audit

Audit baseline: [93551f2](https://github.com/ShamelesAbyss/Symbiote/commit/93551f291165eeff93c6ca8af4ba47b7cbdae418), package v0.21.0. This is a static inspection of the checked-in implementation and published release metadata, not an execution or security certification.

## Runtime

`main.rs` enters the terminal alternate screen, draws with Ratatui, polls input and calls `App::step` according to `tick_ms`. A fresh world is initialized in `App::new`; a compatible saved ecosystem can take precedence. The renderer warns below 50×20 terminal cells. The source is CPU-only.

| Cadence (world ticks) | Work |
|---|---|
| Every step | PatternField decay/diffusion, particle update, ecological zones, measurement and memory |
| 16 | Axiom Lattice and periodic substrate update (separate age checks) |
| 64 after warmup | Native reproduction and selection |
| 72 | Deposit to substrate, cluster and species update |
| 96 conditional | Additional substrate update under recovery pressure |
| 180 / early 120 | Migration pressure |
| 240 after warmup | Cluster-based matrix reinforcement |
| 360 | Environment shift; axiom status telemetry |
| 560 | Rule matrix evolution and generation increment |
| 1800 | Persistence checkpoint |

The application initializes 576 particles, caps at 1760 and uses an eight-slot interaction matrix. `Tribe` currently defines six variants and `Tribe::from_index` wraps modulo six; the eight-slot matrix and six-variant mapping are worth reconciling in future work. The genome includes perception, hunger, bonding, volatility, orbit, membrane, metabolism and fertility.

The substrate has seven occupied roles plus empty cells. Smarticle math is wired into `CellularAutomata::tick` and `apply_smarticle_motility`, despite a stale module-level comment saying otherwise. Roots are excluded from migration. The separate Axiom Lattice classifies dormant, static, oscillating, translating, expanding, collapsing and chaotic patterns; its imprint feeds reproduction. These are heuristic computational categories.

## Persistence boundaries

`App::save_ecosystem` writes the schema marker and JSON directly. `MemoryBank::save` separately writes the session archive. `save_all` ignores returned errors. Loading validates the schema and deserializes state, then reconstructs PatternField, Axiom Lattice, Smarticle rules and camera. This means restored worlds do not reproduce all transient state exactly.

## Audit findings and future engineering

| Finding | Recommended work |
|---|---|
| v0.21.0 release exists; no attached assets | Add reproducible release builds if desired |
| No GitHub Actions workflows, explicit unit tests or integration test directory at baseline | Add tests for seed rules, lineage, substrate, roots, persistence and a CI matrix |
| Direct save writes and suppressed errors | Atomic replacement, surfaced errors, backups and migration tests |
| Eight-slot matrix / six tribe variants | Clarify intent and align mapping or document reserved slots |
| Restored fields are reconstructed | Serialize transient state if exact replay is a goal |
| No headless entry point or GPU feature | Keep current terminal path; consider a separable benchmark harness before expanding compute |
| Stale comments and inherited README claims | Align code comments and documentation with the actual integration |
| No verified benchmark or Android CI | Establish reproducible workloads and device tests before performance or portability guarantees |

The branding update intentionally does not modify the simulation, add dependencies, fix these runtime issues, or assert new performance results.

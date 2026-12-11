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

## III · Velocity (complete)

Chronicle passed Windows and Linux for `7c5a049` (42 tests), merged as `46fae0b313bc83094e6ca58ffa26700e22f7eade`. Start profiling from that CPU reference before changing production dynamics. See [Velocity benchmark](VELOCITY.md) for commands, host and results.

### Velocity closure candidate

The CPU spatial grid plus independent frame/step pacing passed 48 local tests and real Linux terminal smoke. At a fixed 1,760-particle seed and 80-step workload, the paired median moved from 39.231 to 94.759 ticks/s with matching state fingerprints. The brute-force CPU reference is retained. [Method, results and caveats](VELOCITY.md). Exact push and PR workflows passed on Windows and Linux at `9671fe7`. Merged as `35fe44054177f7fb5e8961a3fb3b85c88d5cb644`. No release.


## IV · Morphogenesis (complete)

A first opt-in checkpoint must make persistent bonds change simulation state, not simply assign new glyphs to existing colonies. Acceptance requires a bounded graph keyed by the living entity roster, inherited and mutable development parameters, bounded elastic response and auditable energy transport, isolation of ordinary worlds, replay after saving with morphology enabled, and a discoverable Ratatui control tested through the real launcher.

A build that meets that checkpoint is not by itself proof of robust multicellularity. Subsequent work must establish distinct membrane and appendage mechanics, segmentation, functionally differentiated roles, and observed fragmentation and reproductive effects. Use fixed fixtures for mechanism tests and multiple reproducible seeds for exploratory outcomes. No claim of biological realism or global energy conservation.

### Morphogenesis closure candidate

Press `m` to enable the experimental body graph. The terminal draws verified bond endpoints under cell glyphs and highlights strain. Toggle it off to retain the graph while the ordinary world continues; dead nodes are pruned even while dormant. Untouched worlds retain version-2 Chronicle snapshots and their existing reference fingerprint. A world that has opted in uses version 3 to prevent older binaries from silently stripping its graph. Use `--seed U64` first if you want a disposable trial.

- Bounded, persistent elastic bonds use stable living IDs. Inherited adhesion, elasticity, polarity, role and branching budget mutate with deterministic offspring seeds. Long-range bonds break under excessive strain. Measured fragmentation counts bond failure that increases connected component count, independently of colony labels.
- Membrane cycles use stronger bonds and favor local closure. Articulation joints flex more than structural links, and excluding those joints reveals mechanical segments. Growth tips favor axial neighbors. Only bonded cells receive functional specialization: tips feed on eligible existing substrate and have a small lower reproduction threshold; membrane/scaffold cells have a higher threshold and membrane cells can trade energy for partial injury protection.
- Conductive bonds redistribute energy within the graph, with bounded per-edge flow; damaged bonds consume energy to heal. This does not certify conservation for the full legacy world. These are computational mechanisms, not a promise of stable bodies or specific emergent species.

Verification covered a real opt-in terminal launch/save/reopen, byte-identical v3 replay on a fixed fixture, enabled-state parity against the reference neighbor kernel, and three fixed 520-tick runs through reproduction and census intervals. Shape frequencies in mature worlds, opt-in throughput and Windows interactive behavior are not established. Exact Windows/Linux CI is required before merge; no release.

Initial Windows CI passed 65 of 66 tests; the failed assertion used a Linux-only hash as a Windows oracle. Both runners now compile the exact Velocity baseline and candidate with the same local toolchain and compare seeded world fingerprints on that host. The cross-platform Rust test compares full version-2 bytes against an untouched twin; this does not assert bitwise replay across operating systems.


Morphogenesis passed Linux and Windows at `2b1f36b`: 66 tests each, optimized binaries, Linux terminal smoke, and exact same-run default world parity against Velocity on both systems. Windows and Linux each matched the Velocity binary on their own platform, not each other. Merged as `9ad2192983c3bc779c186b2997ff2947bd8064fd`. No release.

## V · Symbiosis (complete)

Start from the verified Morphogenesis merge. Acceptance requires real local relationships with distinct costs and benefits, a finite resource field and chemical signaling, and ledger equations whose units and scope are explicit. Use reproducible fixtures for cooperative and asymmetric interactions before drawing conclusions about mature ecosystems. When never enabled, the new layer must not change pre-existing worlds or archive bytes. No release.


### Symbiosis mechanism notes

The relationship pass considers only local eligible participants. Producers can exchange food for a recycler's protection, commensals can capture otherwise dissipated host waste, parasites draw down host balances, and dependent cells pay additional upkeep when they lack nearby hosts. Predatory contact can involve a second hunter only if both hunters can reach the same unprotected prey. The ecology engine counts transfers before conversion, conversion losses, and maintenance dissipation. Dense spatial bins deliberately bound neighbor sampling and are not a complete census of every contact; stable ID order is deterministic but can bias dense cases.

The separately metered field distributes local finite nutrient stock proportionally among simultaneous requests. It adds a bounded abiotic supply and records recycled contributions, withdrawal, and remaining stock. Signals have closed-boundary diffusion and a measured decay sink. Nutrient stock, signal, and particle energy are distinct quantities. The accounting applies to this experiment's own step only, not to legacy Genesis processes, which still have sources and sinks not covered by this ledger.

A v4 replay test uncovered a one-ULP input rounding difference: archived nutrient stock `3.9829999999999997` decoded as `3.983` under the default parser. Enable serde_json's existing exact float round-trip feature (no dependency or lockfile changes). Preserve default v2 archive encoding and continue testing older snapshots and active morphology replay.

### Symbiosis closure candidate

Press `s` to start or pause the experiment independently of Morphogenesis. Ecological guilds differ in baseline nutrient demand and sensitivity to the diffused chemical field; the signal is a non-energy tracer of recycling, not an unmetered energy source. The footer shows latest uptake and selected relationship counts. `archive history [NAME]` includes the last accounted turn with distinct nutrient, signal, and particle energy ledgers; it does not claim to store every historical Symbiosis event. A saved or paused experiment uses v4; worlds that have not enabled it still use their original v2/v3 format.

Local Linux: 78 tests, including six relationship fixtures and three field fixtures, exact active v4 replay, and two 520-tick runs with the body graph disabled vs. enabled that passed the balance checks and retained valid archives. These tests establish the mechanisms and limited accounting, not long-term coexistence or ecosystem stability. No release. Exact Windows/Linux CI and disabled-path parity are merge gates.


Exact Windows and Linux push/PR CI passed at `2d0ef73` with 78 tests, same-host default state parity, optimized builds, and real-opt-in Linux terminal smoke. Merged as `814fed6a49ee3ae6dcc4d39ce081f40e3d5039e6`. No release.

## VI · Cathedral Life (complete)

Track actually connected bodies independently of the legacy colony names. Distinguish body ancestry inferred from surviving memberships, direct cell lineage, and measured morphology: none requires inventing a species name. An enabled bud must be paid for, inserted through the real engine, and connected, not merely drawn. Report differentiated architecture and movement using reproducible metrics; a bonded bud is a new cell, not a separate organism until an independent component is observed.

### Cathedral Life closure candidate

Enable Morphogenesis with `m`, then press `c`. Connected bodies are measured directly from live bonds for branching, cycles, membrane cycles, segment and articulation chain length, cell specialization, species/guild composition, centroid drift, mean cell speed and reserve. These metrics distinguish a slowly moving body from one whose cells are merely moving in canceling directions. Body IDs follow maximum surviving membership; split/fusion evidence requires at least two surviving shared cells and 25% of each endpoint. Observations have a bounded history and expose dropped entries.

A stocked body with a conduit and an intact frontier tip can propose growth beyond its last joint when space is free. The actual App commits at most two linked buds per survey, after a trial graph attachment and native ancestry record succeed. The tested cost is 18 parent energy, 12 inherited, 6 lost; failed proposals do not change energy, graph, or lineage. Fixtures show a graph rupture can leave two components eligible to grow. A newly attached bud remains part of the parent component until disconnection is observed; this is not proof of separate organism reproduction, a particular named species, or stable evolutionary emergence.

`archive history [NAME]` reports real body measurements, the observed ancestry ledger, and the latest paid bud. Cathedral requires morphology but does not require Symbiosis. States with Cathedral use v5 and fail closed in older loaders; untouched versions retain their existing encodings. No release.

Local Linux verification uses a deliberately constructed viable connected graph for the actual paid bud, validates rejection of downgrades, and compares exact v5 bytes immediately and after simulation. A separate seeded 520-tick world observed bonded bodies and reproduced its continuation after a mature census. These are reproducible tests, not population-level emergence rates. Exact Windows/Linux CI remains the merge gate.


Cathedral Life passed push and PR workflows on Windows and Linux at `9520ee8` (90 tests each), legacy default-state parity, real Linux terminal reopen, and verified observer/archive behavior. Merged as `448c4ac0d8d9b68dae829bb246bfdffe97c9b796`. Fixtures verify mechanics; no claim of long-run spontaneous emergence, and no release.

## VII · Gaia (complete)

Make regional conditions matter through actual movement and energetic effects, not prescribed organisms. Keep presets reproducible and independently restorable, keep dormant worlds untouched, and record field pressure without claiming global conservation. Optional climate should sustain negative space: disturbances and scarcity can reduce local suitability, not refill empty regions to a quota.

### Gaia closure candidate

Press `g` to enable or pause climate, `G` to switch between Temperate, Arid, and Estuary. Each initialized preset retains its own field clock and scars, even while inactive. A seeded spatial field has temperature and moisture gradients, channel and basin structure, seasonal drought/bloom, bounded currents, and patch-scale disturbances followed by slow recovery. Empty space remains meaningful; this layer never inserts organisms to reach a quota.

The engine applies sampled currents to particle velocity and debits actual upkeep under heat, dryness and local damage. Fertility reduces some upkeep; it does not credit particle energy. The habitat nutrient index has its own replenishment, sink and rounding figures, separate from living particle energy and the Symbiosis resource stock. `archive history` reports each initialized preset and its last measured effects. The terminal marks sparse climate cues only where it would otherwise render empty space. New environments persist as v6; prior worlds and experiments keep their original archive encodings. No release.

Local Linux: 100 tests, including independent preset retention, actual energy debit and motion, deterministic 32×32 climate replay, corrupted/downgraded archive rejection, and a 780-tick engine run through all four seasons. After scenario switches, the original field sample and stage were recovered exactly and subsequent v6 replay matched. These are model results, not real climate predictions. Windows/Linux CI is required before merge.


Gaia passed exact Windows/Linux push and PR CI at `e9dfb22`, 100 tests on each platform, default-world parity and real terminal scenario persistence. Merged as `b621df610581d2f89b5a1f82763a5020bad2f1cd`. No release.

## VIII · Observatory (complete)

Keep the original terminal habitat view and its controls available. Improve clarity through optional high-resolution mapping, constrained palettes and instrument overlays, stable live selection and recorded-only ancestry. Snapshot export must be machine-readable and non-destructive; observation controls must not perturb simulation. Run real viewport/effects smoke on Linux, small-terminal checks, and the normal Windows/Linux gates. Do not claim native Windows or Termux terminal testing without evidence.

### Observatory closure candidate

The original terminal mode remains the default. Press `b` for an actual 2×4 Braille subcell raster, `p` to cycle terrain-aware palettes, `h` for high contrast, `f` for fuller habitat, and `v` for a density minimap and camera footprint. `i` opens the inspector; `Tab` / `Shift+Tab` choose stable live entities, `Enter` follows, and `Esc` clears. Arrow, scrolling, pause and zoom controls are retained, and `[` / `]` add keyboard zoom. Manual pans exit following; no mouse click-to-select claim.

The inspector displays measured population and classified richness tails, health and energy, raw genome values, and physical cell lineage with missing founder evidence marked unknown. `symbiote archive inspect [NAME] --output PATH [--entity ID]` exports verified snapshot data without overwriting an existing file or modifying an archive. It does not invent historical display samples from one saved state. Observation options are session-local; fixtures verify that they do not change archived ecosystem bytes.

The Linux test exercises a real terminal at tiny, compact, and normal sizes, with multiple viewport changes and terminal mode cleanup. Windows build and tests do not by themselves certify Windows Terminal or Android Termux device rendering. No release.


Observatory passed exact Windows/Linux push and PR CI at `57f7c64` with 109 tests each, default-world parity, and real Linux terminal resize/Braille/inspection/export checks. Merged as `5fbac38c9da22d8c8f4a067d331ed9d8df57b0c6`. No release.

## IX · Multiverse (complete)

Build a true headless, isolated laboratory. Primordia's headless entry point was reviewed for useful experimental conventions: fixed seed, explicit field size, fixed ticks, periodic measurements, and no writes to interactive saves. Symbiote keeps its own particle/Chronicle engine and measures its own ecology; it does not import Primordia's Lenia metrics, physics, or dependencies. Use shared seeds across variants, record all parameters, report legacy automatic remnant reseeding separately from sustained survival, and make every archived endpoint reopenable.

### Multiverse closure candidate

`experiment run` and `experiment sweep` start reproducible worlds with explicit seeds, step counts, optional sampling intervals, initial populations, configurable substrate grid sizes and existing climate/morphology switches. `--width` / `--height` control the habitat grid, not the normalized world coordinate range. Sweeps pair seeds across climate variants. Jobs share neither state nor saves; worker count and aggregate run budgets are bounded, reports retain input order, and measured CSV rows and archive bytes are independent of worker completion order on the same runner.

Each new output folder contains `metrics.csv`, a versioned `report.json`, and native JSON Chronicle endpoints that can be imported and reopened with existing archive commands. No ordinary saves or prior experiment files are overwritten. Measured values include founder survival, population minima, classified species richness and Shannon diversity, committed life events and legacy remnant reseeds, and actual bonded shapes/ancestry when enabled. An engine reseed is distinct from a zero population observed at the end of a tick; short trials do not establish long-term survival rates. The trajectory report contains deterministic measurements, not throughput claims.

Local Linux: 118 Rust tests include serial versus parallel byte equality, true climate divergence at a matched seed, rejected budgets, exact endpoint replay, and a real remnant fallback after a fixture with six recorded deaths. The actual release-mode CLI produced four paired-seed endpoints with matching CSV and snapshot bytes at one versus two workers, refused an existing output, and imported the requested Temperate endpoint without creating an ordinary save. The same CLI smoke now runs on Windows and Linux in CI. No release until Ascension.


Exact Windows/Linux CI passed at `2527f54`, including all 118 tests and a real CLI sweep verifying archive equality at one and two workers, read-only isolation, and import. Merged as `617618cd52e0f645d69e30ba5dc0ec9c2cb5c611`. No release before the certification gates.

## X · Ascension (certified)

Certify v0.22.0 with locked Rust builds on Windows and Linux, executable and extracted-package smoke, measured long runs and bounded samples, same-host CPU reference parity, corruption and migration fixtures, and checksums. Production owner settings remain untouched. The release workflow may only promote a certified target revision. The original branding files and the complete memorial tail must match the baseline bytes.

The [Estuary capture](media/ascension-estuary.svg) is a projection of actual particle coordinates and bond endpoints from the merged Multiverse engine `617618c`, not a rendering of invented organisms. It records 525 particles and 1,013 bonds at tick 512:

```sh
symbiote experiment run --seed 5701 --steps 512 --every 128 --population 576 --width 64 --height 36 --scenario estuary --morphology --symbiosis --cathedral --output estuary-capture
```

### Ascension certification candidate

Ascension addresses the inherited lint failures rather than muting them. Floating-point min/max stages that intentionally treat NaN are preserved, as are kernel interaction order and the independent CPU reference. Source and lockfile version are 0.22.0. The separately [recorded Linux soak](ASCENSION-VERIFICATION.md) was run on the exact preceding Multiverse commit and is not a checksum record for the release packages. Candidate CI reruns the Linux verification using the extracted package, rechecks seed/census and archive parity, verifies Windows PE and Linux ELF architecture, and exercises both packaged executables. No public promotion without an explicit release marker added after candidate verification.

Exact candidate `11ca423942fcb82165e96f2294377d981b8ac4d7` passed both native package verification jobs and the two Foundation matrices. It was merged as `cd60066648cdceee677bf1fcb85c90fb910fc5db`. The strict candidate detected no Clippy warnings, verified package SHA-256, exercised real Windows and Linux binaries, and completed the Linux package soak. Stable publication requires the separately added release marker and its final checksum round trip; the earlier candidate created no public release.

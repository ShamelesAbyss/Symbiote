<div align="center">

<img src="assets/brand/symbiote-hero.svg" alt="SYMBIOTE — The world remembers. Life evolves. The ecosystem keeps its scars." width="100%"/>

# Symbiote

**A living artificial ecosystem, written in Rust.**

### v0.22.0 · CAMBRIAN ASCENSION

*Life takes form. The world remembers.*

[![Release](https://img.shields.io/github/v/release/ShamelesAbyss/Symbiote?style=flat-square&color=74d8b4&label=release)](https://github.com/ShamelesAbyss/Symbiote/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-native-74d8b4?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT-eab66a?style=flat-square)](LICENSE)
[![Interface](https://img.shields.io/badge/interface-terminal-79b8e8?style=flat-square)](#the-observatory)
[![Archetypes](https://img.shields.io/badge/archetypes-11-bd96e8?style=flat-square)](#archetype-atlas)
[![Persistence](https://img.shields.io/badge/ecosystem-persistent-74d8b4?style=flat-square)](#a-world-that-remembers)

[Run](#get-symbiote) · [Cambrian](#cambrian-ascension) · [Ecology](#living-systems) · [Archetypes](#archetype-atlas) · [Controls](#the-observatory) · [Memory](#a-world-that-remembers) · [Experiments](#multiverse) · [Engineering](#under-the-canopy) · [History](#evolutionary-milestones)

</div>

**The empty space is part of the ecology.**

Symbiote is a persistent artificial-life simulation where genome-bearing particles develop relationships with one another and with a changing environment. Colonies organize, migration corridors reinforce, roots become terrain, resources disappear and lineages adapt. The world accumulates traces of its own history, influencing what survives next.

Unlike a pure cellular-field simulator, Symbiote couples discrete organisms, a living substrate, an ecological memory field and a Conway-inspired heredity lattice. Its species have explicit behavioral strategies; the larger ecosystem is not a scripted story.

No browser, desktop framework or required GPU. Just a native Rust terminal observatory.

*The hero and diagrams are original conceptual artwork, not captured simulation frames.*

<figure>
  <img src="docs/media/ascension-estuary.svg" alt="Seed 5701 Estuary at tick 512: four groups of bonded particles near the edges with an open center" width="100%"/>
  <figcaption><strong>Estuary, seed 5701, tick 512:</strong> 525 particles and 1,013 bonds. Actual Chronicle snapshot rendered from recorded coordinates, not concept art.</figcaption>
</figure>

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## Cambrian Ascension

Ten integrated engineering milestones transform the original particle ecology into a native, inspectable experimental laboratory. The original ecology remains the default; the new simulation layers are opt-in.

| Milestone | Shipped capability |
|---|---|
| **I · Foundation** | Corrected cluster identity and local archetype scope, terminal cleanup, bounded input and cross-platform tests. |
| **II · Chronicle** | Versioned snapshots, recovery generations, named archives and recorded cell/colony ancestry. |
| **III · Velocity** | Spatially indexed particle interactions, retained brute-force reference and independent frame pacing. |
| **IV · Morphogenesis** | Persistent elastic bonds, inherited developmental roles, conductive energy exchange and paid healing. |
| **V · Symbiosis** | Local resource trading, protection, parasitism, host dependence, cooperative predation and scoped accounting. |
| **VI · Cathedral Life** | Connected-body measurements, membership-based ancestry, split/fusion records and reserve-funded frontier buds. |
| **VII · Gaia** | Temperate, Arid and Estuary climates, independent seasonal clocks, currents, disturbances and persistent scars. |
| **VIII · Observatory** | True 2×4 Braille raster, contrast, minimap, live inspection, tracking and safe JSON export. |
| **IX · Multiverse** | Bounded parallel seeded experiments, climate sweeps, CSV/JSON metrics and reopenable world endpoints. |
| **X · Ascension** | 118 tests on Windows and Linux, strict Clippy, native package checks, Linux soak and checksum-verified stable publication. |

[Engineering ledger](docs/CAMBRIAN.md) · [Release notes](docs/releases/v0.22.0.md) · [Certification workflow](https://github.com/ShamelesAbyss/Symbiote/actions/runs/48747748493)

## Get Symbiote

Download the native executable or portable package from [GitHub Releases](https://github.com/ShamelesAbyss/Symbiote/releases/latest). Windows users should launch the EXE from Windows Terminal or PowerShell. Linux users can extract the x86_64 archive and run `./symbiote`. Check the downloaded package against `SHA256SUMS.txt`. No Rust installation is needed for a compatible prebuilt binary.

To build from source, install a stable [Rust toolchain](https://rustup.rs/) and use a terminal with ANSI color and Unicode support.

```sh
git clone https://github.com/ShamelesAbyss/Symbiote.git
cd Symbiote
cargo run --release
```

| Environment | How to run |
|---|---|
| Windows | Windows Terminal or another Unicode-capable terminal; x64 EXE/ZIP or Cargo |
| Linux / macOS | Linux x86_64 archive on supported glibc systems; Cargo on macOS or other hosts |
| Android / Termux | CPU source-build target; use a sufficiently large terminal viewport |

<details>
<summary>Android / Termux</summary>

```sh
pkg update
pkg install rust git
git clone https://github.com/ShamelesAbyss/Symbiote.git
cd Symbiote
cargo run --release
```

The compact habitat view needs at least 28 columns × 10 rows; use 50 × 20 or larger for the panel layout. Android hardware and Termux font rendering are not independently certified.

</details>

See [GitHub Releases](https://github.com/ShamelesAbyss/Symbiote/releases/latest) for portable **Cambrian Ascension** builds and SHA-256 checksums. These are native terminal binaries, not a Windows GUI, APK or GPU runtime. Back up your `memory/` directory before testing an existing world.

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## Living systems

<img src="assets/brand/symbiote-ecology.svg" alt="Conceptual diagram of the ecological feedback between particles, substrate, PatternField, lineages, Axiom Lattice and memory." width="100%"/>

| Layer | What it contributes |
|---|---|
| **Primitive life** | Moving particles with health, energy, mass, tribe, genome and rare traits. Seeded attraction/repulsion, local forces and environmental pressure influence motion. |
| **Living substrate** | Conway-inspired propagation, life, nutrients, spores, mutagens, nests, dead cells and protected roots. |
| **Smarticle morphogenesis** | Seeded seven-role interaction rules add push/pull and growth/decay/mutation bias; life, spores, nutrients and mutagens can migrate in eight directions. |
| **PatternField** | Diffusing, decaying and reinforced ecological traces for danger, growth, cohesion, drift, stability and territorial behavior. |
| **Colony dynamics** | Cluster tracking, membranes, maturity, settlement, migration and reinforcement. |
| **Inherited lineages** | Species assignment, mutation, offspring traits, archetype specialization and extinction tracking. |
| **Axiom Lattice** | A separate B3/S23 cellular automaton classifies abstract patterns and influences offspring genomes through imprints. |
| **Environmental memory** | Session telemetry feeds adaptive pressure for mutation, density, resource balance and navigation. |

### Genesis: survival rather than constant population injection

A fresh habitat is initialized with **576 primitive particles**, a 64×36 substrate and 96×48 PatternField and Axiom grids. The particle population is capped at 1,760. The configured initial tick interval is 120 ms, not a measured frame rate.

Routine particle refill and random substrate dumping were disabled in the Genesis redesign. Reproduction, resource availability, genome fitness and environmental pressure determine much of the subsequent population. There is an explicit exception: if the population falls to zero, the extinction failsafe can seed a 128-particle remnant.

The substrate is described as closed-loop in the v0.21.0 release. This refers to the removal of continual random dumping, not a proven conservation law or a thermodynamically closed system.

### Roots become geography

Root and trunk cells are protected terrain. The root system grows upward from a bottom-seeded foundation. Life negotiates barriers and routes around persistent structures, making mature terrain part of the selective environment. The Smarticle migration path excludes roots as both moving and receiving cells.

### From particles to connected bodies

Press `m` to enable Morphogenesis. Stable entity IDs anchor a bounded elastic bond graph: inherited adhesion, polarity and roles influence connection, energy transport, injury protection and feeding. Press `c` (with Morphogenesis enabled) to measure connected bodies, branching, loops, segments and body ancestry. Buds require available reserves, a viable frontier and a valid physical joint; a linked bud is not an independent organism until separation is observed.

Press `s` to enable Symbiosis. Local relationships can exchange resources or impose costs, with a finite nutrient field and separate chemical-signal and particle-energy ledgers. These balances cover the experimental mechanisms, not the entire legacy ecology.

Press `g` to enable Gaia and `G` to cycle Temperate, Arid and Estuary. Local temperature, moisture, wind, seasonal changes and persistent habitat scars affect movement and upkeep. Each initialized climate retains its own history. None of these mechanisms guarantees stable multicellularity or the emergence of a particular species.

### An invisible nervous system

PatternField traces, hunger, fear, growth and danger signals can shape behavior without dominating the screen. The renderer prioritizes movement, territory, ecological negative space and meaningful organism silhouettes. Signal rendering was disabled in v0.21.0 while its internal behavior remained active.

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## Archetype atlas

<img src="assets/brand/symbiote-archetypes.svg" alt="The eleven Symbiote archetypes and their terminal glyphs." width="100%"/>

The eleven roles are derived from genomes, rare traits, cluster characteristics and species inheritance. These are implemented behavioral biases and ecological strategies, not eleven entirely independent physics engines or proof of emergent biological species.

| Glyph | Archetype | Ecological strategy |
|:---:|---|---|
| `›` | **Swarmer** | Cooperative flocking and friendly density. |
| `▲` | **Hunter** | Predatory movement and hostile-density pressure. |
| `Ө` | **Grazer** | Growth-rich substrate and fertility. |
| `◌` | **Orbiter** | Orbital motion around populated regions. |
| `※` | **Parasite** | Host proximity, fear and infiltration. |
| `▣` | **Architect** | Bonding, membranes and structural stability. |
| `◉` | **Leviathan** | Rare high-mass, durable, slower-moving life. |
| `§` | **Mycelial** | Cooperative growth and nutrient-rich networks. |
| `◇` | **Phantom** | Volatile, evasive movement in danger-prone regions. |
| `♻` | **Harvester** | Resource extraction and substrate consumption. |
| `Ω` | **Reaper** | Predation on harvesters and population pressure. |

The evolutionary progression is **primitive particles → differentiated archetypes → inherited lineages → mature populations → axiom-imprinted descendants**. The Cathedral experiment measures connected and differentiated bodies, buds and their observed ancestry. It does not script species or guarantee the emergence of named lifeforms.

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## The observatory

The Ratatui interface devotes the main area to the habitat, with adjacent rules, clusters, species and event panels. Six gauges track energy, cohesion, chaos, drift, population and matrix pressure.

Use the camera to explore localized structures while the ecosystem continues evolving. Zooming changes observation, not the underlying simulation resolution.

| Control | Action |
|---|---|
| `Space` | Pause / resume |
| `+` or `=` / `-` | Increase / decrease simulation speed |
| Arrow keys | Pan camera |
| Mouse wheel or `[` / `]` | Zoom in / out |
| `b` / `p` / `h` | Braille raster, palette, high contrast |
| `f` / `v` | Full habitat view, minimap |
| `i` / `Tab` / `Shift+Tab` / `Enter` / `Esc` | Inspector, next/previous live entity, follow, clear selection |
| `m` / `s` / `c` | Morphogenesis, Symbiosis, Cathedral (requires Morphogenesis) |
| `g` / `G` | Gaia on/off, cycle supported climates |
| `0` | Reset camera |
| `r` | Reset the current ecosystem |
| `n` | Generate a new world seed |
| `q` | Save and quit (default writable world only) |

Reset and new-world commands replace the active ecosystem; back up the memory directory before experimenting if you want to preserve a particular lineage. For a disposable trial use `symbiote --seed 5701` (or `cargo run --release -- --seed 5701` from source). Seeded and named-archive viewing sessions are read-only and never replace the default world.

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## A world that remembers

Symbiote attempts to restore an existing ecosystem at startup. It saves on reset, during periodic runtime checkpoints and on normal quit.

```text
memory/
├── chronicle/   # validated generation pair and named archives
└── session_memory.json
```

Chronicle snapshots preserve the pattern field, both Axiom buffers, Smarticle rules, and bounded cell and colony histories. Opt-in experiments are versioned separately within the archive envelope. Legacy worlds can be imported, and a rejected latest generation opens its previous valid save in protected mode when available. File publication depends on filesystem hard links; keep independent backups.

```sh
symbiote archive save first-world
symbiote archive list
symbiote archive history first-world
symbiote archive inspect first-world --output observation.json
symbiote archive open first-world
symbiote archive export first-world first-world.json
```

Archives use version 2 for untouched worlds and versions 3–6 for worlds that have opted into Morphogenesis, Symbiosis, Cathedral or Gaia. Older loaders reject unsupported formats rather than dropping experimental state. Replay tests are same-host, not a cross-platform bitwise guarantee. See the [Cambrian engineering ledger](docs/CAMBRIAN.md) for limits and verification.

## Multiverse

Run independent headless worlds without touching the ordinary interactive save. Compare identical starting seeds under different conditions, or recreate the recorded Estuary capture:

```sh
symbiote experiment run --seed 5701 --steps 512 --every 128 --population 576 --width 64 --height 36 --scenario estuary --morphology --symbiosis --cathedral --output estuary-capture
symbiote experiment sweep --seeds 7,8 --scenarios off,estuary --steps 600 --every 60 --workers 2 --output paired-trials
```

Each new output directory contains `metrics.csv`, `report.json` and native Chronicle endpoints. Import a selected endpoint using `symbiote archive import NAME SOURCE`, then open it by name. Existing output paths are refused; workers are bounded from 1 to 8 and runs have explicit aggregate budgets. `--width` and `--height` change the substrate grid, not the normalized world coordinate range. Reported population, species diversity, founder survival, remnant reseeds and bonded phenotypes are measured model quantities. The documented four-trial fixture reproduced identical reports and endpoints at one and two workers on each tested OS.

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## Under the canopy

Symbiote is a single Rust binary using Ratatui, Crossterm, Rand, Serde, Serde JSON and Anyhow. The runtime coordinates particle physics, substrate automata, ecological pressure and telemetry at different cadences.

| Source | Responsibility |
|---|---|
| [main](src/main.rs) / [app](src/app.rs) | Entry point, event loop, ecosystem orchestration and save lifecycle |
| [sim](src/sim.rs) / [particle](src/particle.rs) | Forces, health/energy, genetics, reproduction and selection helpers |
| [species](src/species.rs) / [cluster](src/cluster.rs) | Archetype classification, species and colony tracking |
| [automata](src/automata.rs) / [smarticles](src/smarticles.rs) | Substrate transitions, signals, seeded interaction rules and motility |
| [tree](src/tree.rs) | Root/trunk growth, terrain policy and avoidance |
| [field](src/field.rs) / [pattern](src/pattern.rs) | Reinforcement, ecological memory and local pattern interpretation |
| [life](src/life.rs) | Axiom Lattice, B3/S23 pattern states and heredity imprints |
| [ecology](src/ecology.rs) / [density](src/density.rs) | Environmental zones and population/substrate pressure |
| [memory](src/memory.rs) | Persistent statistics and adaptive feedback |
| [render](src/render.rs) / [observer](src/observer.rs) | Terminal habitat, camera, Braille, tracking and accessibility |
| [archive_store](src/archive_store.rs) / [chronicle_schema](src/chronicle_schema.rs) / [named_archives](src/named_archives.rs) | Validated generations, versioned snapshots and named archive I/O |
| [lineage](src/lineage.rs) / [colony_history](src/colony_history.rs) | Stable cell identity and bounded cell/colony ancestry |
| [morphology](src/morphology.rs) / [cathedral_lineage](src/cathedral_lineage.rs) | Physical bonds, developmental roles, body graph and ancestry |
| [symbiosis](src/symbiosis.rs) / [symbiosis_field](src/symbiosis_field.rs) | Local ecological relationships and separate resource/signal balances |
| [gaia](src/gaia.rs) | Seeded climate, weather, habitat gradients and disturbances |
| [observatory_metrics](src/observatory_metrics.rs) / [pacing](src/pacing.rs) | Observation measurements and independent frame/step timing |
| [multiverse](src/multiverse.rs) / [multiverse_cli](src/multiverse_cli.rs) | Headless experiments, bounded sweeps, CSV/JSON and endpoints |
| [terminal_session](src/terminal_session.rs) / [archive_cli](src/archive_cli.rs) | Terminal restoration and archive commands |

[Current Cambrian engineering ledger](docs/CAMBRIAN.md) · [Historical v0.21.0 architecture audit](docs/ARCHITECTURE.md) · [Brand system](docs/BRAND.md)

### Build and validation

```sh
cargo build --locked --release
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

Windows/Linux CI passed formatting, strict Clippy, 118 tests, optimized builds, archive safety and isolated experiment replay. The native packages passed executable/architecture checks and the release workflow re-downloaded draft assets and checked their digests before public promotion. [Certification run](https://github.com/ShamelesAbyss/Symbiote/actions/runs/48747748493).

### Measured performance

| Particles | Reference median TPS | Indexed median TPS | Speedup |
|---:|---:|---:|---:|
| 576 | 341.386 | 705.031 | 2.07× |
| 1,152 | 89.719 | 204.247 | 2.28× |
| 1,760 | 39.231 | 94.759 | 2.42× |

[Velocity methodology](docs/VELOCITY.md): Linux AMD EPYC 9V74 cloud runner, release build, single simulation thread, seed 5701, eight warmup ticks and 80 measured ticks per sample; three paired repetitions per population. All paired state fingerprints matched. Headless throughput is not terminal FPS, mature-world throughput or a guarantee on another machine. CPU only; no WGPU backend is required.

### Evidence of structural life

The [pre-release Ascension soak](docs/ASCENSION-VERIFICATION.md), at Multiverse commit `617618c`, recorded 6,144 normal ticks and 8,192 all-enabled Estuary ticks. The latter contained a paid linked bud, 31 retained fusion records, eight split records and a final 491 bonds across three connected bodies (largest: 268 members). The largest sampled body reached 450 members; membrane cycles reached 72 but ended at zero. Both worlds imported and re-exported byte-for-byte. The extracted Linux release package separately passed the same full soak gates. These observations are specific to the tested seed and settings, not proof of sustained emergent species, indefinite leak-free operation or global energy conservation.

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## Evolutionary milestones

| Release | Focus |
|---|---|
| [v0.22.0](https://github.com/ShamelesAbyss/Symbiote/releases/tag/v0.22.0) | Cambrian Ascension: replayable worlds, bonded bodies, living climates and headless experiments |
| [v0.21.0](https://github.com/ShamelesAbyss/Symbiote/releases/tag/v0.21.0) | Smarticle morphogenesis, eight-way motility and closed-loop substrate |
| [v0.20.1](https://github.com/ShamelesAbyss/Symbiote/releases/tag/v0.20.1) | Genesis lockdown, natural reproduction and extinction recovery |
| [v0.20.0](https://github.com/ShamelesAbyss/Symbiote/releases/tag/v0.20.0) | Differentiated archetype behavior and inheritance |
| v0.19.x | Axiom divergence and symbolic renderer improvements |
| v0.18.0 | Exploratory camera |
| v0.16–0.17 | Invisible ecology, inheritance and telemetry |
| v0.14–0.15 | Conway substrate and colony propagation |
| v0.8–0.13 | Roots, PatternField, territorial intelligence and morphology-aware visuals |

[Complete release history](https://github.com/ShamelesAbyss/Symbiote/releases) · [Archived development milestones](docs/HISTORY.md)

### Research directions

Open questions include which structures persist over long experiments, how much results vary between seed populations, and what deeper Smarticle interactions change. The new tools make those questions easier to test; they do not settle them.

## Philosophy

Symbiote is an experiment in computational ecology and the persistence of form. It draws on particle-life concepts and John Conway's Game of Life (B3/S23), and explores how explicit local rules can give rise to unexpected collective dynamics. Its simulated organisms are mathematical abstractions, not living or conscious beings.

**Show consequences, not machinery.**

Built by [ShamelesAbyss](https://github.com/ShamelesAbyss). Distributed under the [MIT License](LICENSE).

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

### In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜

<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/symbiote-logo-light.svg"/>
  <img src="assets/brand/symbiote-logo-dark.svg" alt="Symbiote — The world remembers" width="360"/>
</picture>

*Every lineage leaves a trace.*

</div>

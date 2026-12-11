<div align="center">

<img src="assets/brand/symbiote-hero.svg" alt="SYMBIOTE — The world remembers. Life evolves. The ecosystem keeps its scars." width="100%"/>

# Symbiote

**A living artificial ecosystem, written in Rust.**

[![Release](https://img.shields.io/github/v/release/ShamelesAbyss/Symbiote?style=flat-square&color=74d8b4&label=release)](https://github.com/ShamelesAbyss/Symbiote/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-native-74d8b4?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT-eab66a?style=flat-square)](LICENSE)
[![Interface](https://img.shields.io/badge/interface-terminal-79b8e8?style=flat-square)](#the-observatory)
[![Archetypes](https://img.shields.io/badge/archetypes-11-bd96e8?style=flat-square)](#archetype-atlas)
[![Persistence](https://img.shields.io/badge/ecosystem-persistent-74d8b4?style=flat-square)](#a-world-that-remembers)

[Run](#get-symbiote) · [Ecology](#living-systems) · [Archetypes](#archetype-atlas) · [Controls](#the-observatory) · [Memory](#a-world-that-remembers) · [Engineering](#under-the-canopy) · [History](#evolutionary-milestones)

</div>

**The empty space is part of the ecology.**

Symbiote is a persistent artificial-life simulation where genome-bearing particles develop relationships with one another and with a changing environment. Colonies organize, migration corridors reinforce, roots become terrain, resources disappear and lineages adapt. The world accumulates traces of its own history, influencing what survives next.

Unlike a pure cellular-field simulator, Symbiote couples discrete organisms, a living substrate, an ecological memory field and a Conway-inspired heredity lattice. Its species have explicit behavioral strategies; the larger ecosystem is not a scripted story.

No browser, desktop framework or required GPU. Just a native Rust terminal observatory.

*The hero and diagrams are original conceptual artwork, not captured simulation frames.*

<figure>
  <img src="docs/media/ascension-estuary.svg" alt="Seed 5701 Estuary at tick 512: four groups of bonded particles near the edges with an open center" width="100%"/>
  <figcaption>Actual Chronicle snapshot rendered from particle and bond coordinates, not concept art.</figcaption>
</figure>

<p align="center"><img src="assets/brand/symbiote-divider.svg" alt="" width="100%"/></p>

## Get Symbiote

Install a stable [Rust toolchain](https://rustup.rs/) and use a terminal with ANSI color and Unicode support.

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
| `i` / `Tab` / `Enter` | Inspect, select, track a living entity |
| `m` / `s` / `c` | Morphogenesis, Symbiosis, Cathedral (requires bonds) |
| `g` / `G` | Gaia on/off, cycle supported climates |
| `0` | Reset camera |
| `r` | Reset the current ecosystem |
| `n` | Generate a new world seed |
| `q` | Save and quit |

Reset and new-world commands replace the active ecosystem; back up the memory directory before experimenting if you want to preserve a particular lineage.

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
symbiote archive inspect first-world --output observation.json
symbiote experiment sweep --seeds 7,8 --scenarios off,estuary --steps 600 --every 60 --workers 2 --output paired-trials
```

Experiments write only new output directories, with CSV, JSON and reopenable world endpoints. Replay tests are same-host, not a cross-platform bitwise guarantee. See the [Cambrian engineering ledger](docs/CAMBRIAN.md) for limits and verification.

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
| [render](src/render.rs) | Terminal habitat, camera, glyphs, overlays and telemetry |

[Architecture and audit notes](docs/ARCHITECTURE.md) · [Brand system](docs/BRAND.md)

### Build and validation

```sh
cargo build --release
cargo fmt --check
cargo clippy --all-targets
cargo test
```

Windows/Linux CI checks formatting, Clippy, tests, optimized builds, archive safety and isolated experiment replay. The [Velocity benchmark](docs/VELOCITY.md) compares the native spatial index with its CPU reference on matched seeds. No WGPU backend is required.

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

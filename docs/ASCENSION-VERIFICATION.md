# Ascension verification: Linux headless CPU

Source: `617618cd52e0f645d69e30ba5dc0ec9c2cb5c611` (the merged Multiverse engine). Run started 2026-12-11 at 08:22:20 UTC, on a Linux 6.18.64 x86-64 cloud runner with AMD EPYC 9V74 CPUs and nine logical CPUs visible. The benchmark variants ran sequentially. This was a shared cloud host, not a controlled hardware benchmark or a gradient against a shipping release binary.

Built `--release --locked --offline` using Rust 1.100.1 (LLVM 23.1.5). The tested Linux executable SHA-256 was `c2acc4281570645721b49cd449254b532c20ef36b36b24e63be038f38f5b094f`. This identifies the verification build, not a package checksum for another build or platform.

## Matched fixed-population CPU benchmark

Seed 5701, 1,760 particles, eight warm-up ticks and 100 measured ticks per run. Each pair used the same optimized build, settings and seed; only the choice of the indexed or reference kernel changed. Runs alternate order and never overlap each other.

| Pair | Reference ticks/s | Indexed ticks/s | Post-run state fingerprint |
|---|---:|---:|---|
| 1 | 36.666 | 92.187 | `8878fbb74ed4e646` |
| 2 | 35.075 | 97.410 | `8878fbb74ed4e646` |
| 3 | 38.837 | 93.749 | `8878fbb74ed4e646` |
| Median | 36.666 | 93.749 | matched in all six runs |

On this fixture the indexed median was **2.56×** the reference median. This is the headless CPU path including world stepping, not terminal frame rate, GPU throughput, or a cross-platform bit-parity guarantee.

## Long-running worlds

Both started with 96 particles and seed 5089. For each, the completion record was checked against the inspected archive; the original Chronicle was imported using the native named-archive path and re-exported byte-for-byte. Neither run created a default ecosystem save.

| Trial | Grid | Completed ticks | Final living (minimum) | Archive | Bytes | Sampled peak RSS |
|---|---:|---:|---:|---|---:|---:|
| Normal, experimental overlays off | 64×36 | 6,144 | 1,686 (73) | v2 | 1,537,918 | 4,076 KiB |
| Estuary + Morphogenesis, Symbiosis and Cathedral | 72×42 | 8,192 | 281 (76) | v6 | 1,074,081 | 4,064 KiB |

The two long runs are **not** a paired overlay performance comparison: shape, duration and realized population all differ. Their wall times, including up to a second of completion polling, were 30 and 16 seconds respectively. No native remnant reseed was recorded in either fixture.

RSS was sampled from the actual Symbiote process at about 1 Hz. The normal run had 30 samples (first/last 3,052/4,076 KiB; early/late quartile medians 3,512/4,060 KiB). The all-on run had 15 samples (first/last 3,200/4,064 KiB; quartile medians 3,624/4,056 KiB). These observed low resident sizes and finite growth include startup, population changes and retained history. This is not allocation profiling, an unsampled peak limit, or proof against leaks in longer runs.

The all-on v6 archive recorded a real linked Cathedral bud at tick 6,272 (parent entity 824 → child 963, 18 energy debited and 12 inherited), 31 topology fusion records and 8 split records in its retained ancestry. Final state had 3 connected bodies and 491 bonds; largest body had 268 members. Across the 64-tick report samples, largest body reached 450 and membrane cycles reached 72, but the final sample had zero membrane cycles. The observations describe this seed, not a guarantee of comparable structure or universal emergent behavior.

Archive SHA-256, original and native re-export:

- Normal: `fd47a94517257e835a49211ca633e240a1f8ec4c32b8ee5e597bd9d895a5ec2b`
- All-on Estuary: `ebc08010c677d5ee0f71f6fe16e843396b3274498cf41aac1ee54c0716de3d0f`

## Reproduce

```sh
cargo build --release --locked
bash scripts/release-soak.sh target/release/symbiote ascension-results full
```

Use a **new** destination directory. The script retains benchmark CSVs, process RSS traces, experiment outputs, archive copies, inspect JSON and a machine-readable summary. It exits nonzero on failed consistency checks. The `quick` mode verifies the same entrypoints with a single 24-tick pair and 384/512-step trials; it is not a substitute for the full soak. The harness uses Bash, Python 3 and a `ps` implementation providing process RSS; the report above is Linux-only.

This verification did not test Windows GUI behavior, package install/uninstall, GPU execution, or indefinite operation. Packaging, terminal interaction, and compatibility testing are separate checks.

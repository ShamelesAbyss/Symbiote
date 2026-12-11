# Velocity benchmark

Source base: Chronicle merge `46fae0b313bc83094e6ca58ffa26700e22f7eade` plus this instrumented harness, before optimization. Linux x86-64 cloud runner reporting AMD EPYC 9V74, Rust 1.100.1, single simulation thread, release profile. This is wall-clock throughput on the named workload, not a measurement of the user's desktop.

```sh
cargo build --locked --release
for count in 576 1152 1760; do
  for repeat in 1 2 3; do
    target/release/symbiote --benchmark 5701 "$count" 80
  done
done
```

Each run creates a new read-only seeded world, warms up eight ticks and measures 80 complete pre-reproduction steps, without a terminal or disk writes. The instrumented particle phase includes indexing/interaction/particle updates rather than just pair calculation. Timing stops before the saved-state regression fingerprint is calculated. No calibrated LTO or GPU assumptions.

| Particles | Individual ticks/s | Median ticks/s | Particle-phase share | Saved-state regression fingerprint |
|---:|:---|---:|:---|:---|
| 576 | 345.852, 333.799, 366.396 | 345.852 | 97.10–97.49% | `0e3f9f03486ea24a` |
| 1,152 | 89.140, 91.095, 91.074 | 91.074 | 98.75–98.93% | `d04aae56b9745ce0` |
| 1,760 | 42.480, 41.758, 41.223 | 41.758 | 99.18–99.22% | `3fd0b4710053fd3b` |

At 1,760 particles the primary source loop considers up to 3,095,840 directed pairs before filters. Preserving candidate order and side effects matters: test the optimized pass against the CPU reference on identical seeds and boundary cases. These short fixtures do not certify mature-world or render-inclusive 30 TPS.

## Indexed engine: paired results

The integrated binary retains the full-scan oracle under `--benchmark-reference`; `--benchmark` uses the default grid. I ran three sequential reference/grid pairs per population on the same Linux runner with seed 5701, the same eight warmup ticks and 80 measured steps, with no concurrent benchmark. Candidate visits preserve original source index order and the original pair tests; small or unsupported layouts fall back to the reference.

| Particles | Reference median ticks/s | Grid median ticks/s | Grid speedup |
|---:|---:|---:|---:|
| 576 | 341.386 | 705.031 | 2.07× |
| 1,152 | 89.719 | 204.247 | 2.28× |
| 1,760 | 39.231 | 94.759 | 2.42× |

All 18 paired samples matched the expected saved-state fingerprint for their population. The test suite independently compares complete saved state at two additional fixed workloads and checks pair behavior across environments and grid boundaries. The 30 TPS target was exceeded on this headless fixture, not certified on the user's machine or for mature worlds including the renderer.

In three separate 118×36 Linux PTY sessions, verified paused idle over 3 seconds used 0.15–0.17 process CPU seconds and 5,339–5,377 output bytes before pacing. With pacing, each paused sample recorded zero output bytes and no CPU time at the counter’s resolution. This does not mean the application consumes zero CPU under load or on all terminals.

Local integrated checkpoint: 48 Rust tests, fmt, Clippy, optimized build and real Linux terminal smoke passed. Cross-platform CI remains the merge gate; no GPU backend is justified by this fixture alone.

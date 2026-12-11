//! An isolated CPU benchmark over the real World/App step, with no render or saves.
use crate::app::{App, MAX_PARTICLES};
use anyhow::{ensure, Result};
use std::time::{Duration, Instant};

const WARMUP: usize = 8;
const MAX_STEPS: usize = 300;

pub fn run(seed: u64, population: usize, steps: usize, reference: bool) -> Result<()> {
    ensure!(
        (1..=MAX_PARTICLES).contains(&population),
        "population must be 1..={MAX_PARTICLES}"
    );
    ensure!(
        (1..=MAX_STEPS).contains(&steps),
        "steps must be 1..={MAX_STEPS}"
    );
    let mut app = App::benchmark_world(seed, population);
    for _ in 0..WARMUP {
        app.measured_step(reference);
    }
    let started = Instant::now();
    let mut kernel = Duration::ZERO;
    for _ in 0..steps {
        kernel += app.measured_step(reference);
    }
    let elapsed = started.elapsed().as_secs_f64();
    ensure!(
        app.particles.len() == population,
        "population changed during fixed-count run"
    );
    ensure!(elapsed > 0.0, "timer did not advance");
    let fingerprint = app.benchmark_fingerprint()?;

    println!("seed,population,warmup,steps,elapsed_s,ticks_per_s,particle_phase_s,particle_phase_pct,state_fingerprint");
    println!(
        "{seed},{population},{WARMUP},{steps},{elapsed:.6},{:.3},{:.6},{:.2},{fingerprint:016x}",
        steps as f64 / elapsed,
        kernel.as_secs_f64(),
        100.0 * kernel.as_secs_f64() / elapsed
    );
    Ok(())
}

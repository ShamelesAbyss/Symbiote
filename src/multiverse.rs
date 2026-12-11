//! Independent, deterministic fixed-step experiments using the native CPU engine.
//! No disk writes happen here: callers explicitly choose how to store results.
use crate::app::{App, MAX_PARTICLES};
use crate::gaia::GaiaScenario;
use anyhow::{anyhow, ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const MAX_TRIALS: usize = 32;
const MAX_WORKERS: usize = 8;
const MAX_STEPS_PER_TRIAL: u64 = 40_000;
const MAX_STEPS_TOTAL: u64 = 80_000;
const MAX_SAMPLES: u64 = 512;
const MAX_ARCHIVE_BYTES_TOTAL: usize = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ExperimentSpec {
    pub seed: u64,
    pub steps: u64,
    pub sample_every: u64,
    pub population: usize,
    pub width: usize,
    pub height: usize,
    pub scenario: Option<GaiaScenario>,
    pub morphology: bool,
    pub symbiosis: bool,
    pub cathedral: bool,
}

impl ExperimentSpec {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=MAX_PARTICLES).contains(&self.population),
            "initial population must be 1..={MAX_PARTICLES}"
        );
        ensure!(
            (24..=256).contains(&self.width) && (12..=256).contains(&self.height),
            "habitat dimensions must be width 24..=256 and height 12..=256"
        );
        ensure!(
            (1..=MAX_STEPS_PER_TRIAL).contains(&self.steps),
            "step count must be 1..={MAX_STEPS_PER_TRIAL}"
        );
        ensure!(self.sample_every != 0, "sample interval must be positive");
        ensure!(
            1 + self.steps.div_ceil(self.sample_every) <= MAX_SAMPLES,
            "sample interval too short: limit {MAX_SAMPLES} samples including initial and final"
        );
        ensure!(
            !self.cathedral || self.morphology,
            "Cathedral Life requires morphology"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct NativeMetrics {
    pub lineages_born: u64,
    pub lineages_died: u64,
    /// Engine's observed remnant-reseed threshold events, not proof of a zero world.
    pub extinction_events: usize,
    pub dropped_census_events: u64,
    pub bodies: usize,
    pub morphology_bonds: usize,
    pub differentiated_cells: usize,
    pub largest_body: usize,
    pub membrane_cycles: usize,
    pub body_segments: usize,
    pub tracked_body_lineages: usize,
    pub body_ancestry_events: usize,
    pub dropped_body_ancestry_events: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TrialSample {
    pub tick: u64,
    pub population: usize,
    pub initial_founders_alive: usize,
    pub classified: usize,
    pub species_richness: usize,
    /// Measured over the classified roster only, in natural-log units.
    pub species_shannon_nats: f64,
    pub native: NativeMetrics,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExperimentMetrics {
    pub schema_version: u16,
    pub engine_version: &'static str,
    pub spec: ExperimentSpec,
    pub samples: Vec<TrialSample>,
    pub min_population: usize,
    /// First zero-population observation at a completed tick; a legacy reseed
    /// can occur within a tick, in which case this need not be set.
    pub first_zero_tick: Option<u64>,
    pub starting_founders: usize,
    pub final_founders: usize,
    /// Includes all completed ticks, whether sampled or not.
    pub final_tick: u64,
    /// FNV-1a of the canonical final Chronicle bytes (not a security hash).
    pub final_fingerprint: String,
}

#[derive(Debug)]
pub struct ExperimentResult {
    pub metrics: ExperimentMetrics,
    pub archive: Vec<u8>,
}

fn measure(app: &App, founders: &BTreeSet<crate::lineage::EntityId>) -> TrialSample {
    let mut species = BTreeMap::<_, usize>::new();
    let mut classified = 0;
    let mut survivors = 0;
    for p in &app.particles {
        if let Some(species_id) = p.species_id {
            *species.entry(species_id).or_default() += 1;
            classified += 1;
        }
        survivors += usize::from(p.entity_id.is_some_and(|id| founders.contains(&id)));
    }
    let entropy = species
        .values()
        .map(|&count| {
            let p = count as f64 / classified as f64;
            -p * p.ln()
        })
        .sum();
    TrialSample {
        tick: app.age,
        population: app.particles.len(),
        initial_founders_alive: survivors,
        classified,
        species_richness: species.len(),
        species_shannon_nats: entropy,
        native: app.multiverse_metrics(),
    }
}

pub fn run(spec: ExperimentSpec) -> Result<ExperimentResult> {
    spec.validate()?;
    let mut app = App::multiverse_world(&spec)?;
    ensure!(
        app.age == 0 && app.particles.len() == spec.population,
        "experiment did not initialize exactly the requested world"
    );
    let founders: BTreeSet<_> = app.particles.iter().filter_map(|p| p.entity_id).collect();
    ensure!(
        founders.len() == spec.population,
        "experiment founders lack unique stable IDs"
    );
    let mut samples = Vec::with_capacity((1 + spec.steps.div_ceil(spec.sample_every)) as usize);
    samples.push(measure(&app, &founders));
    let mut min_population = app.particles.len();
    let mut first_zero_tick = None;
    for step in 1..=spec.steps {
        app.step();
        ensure!(
            app.age == step,
            "engine did not advance to requested experiment tick {step}"
        );
        min_population = min_population.min(app.particles.len());
        if app.particles.is_empty() && first_zero_tick.is_none() {
            first_zero_tick = Some(app.age);
        }
        if step == spec.steps || step % spec.sample_every == 0 {
            samples.push(measure(&app, &founders));
        }
    }
    let final_founders = samples.last().expect("final sample").initial_founders_alive;
    let archive = app.multiverse_snapshot_bytes()?;
    let hash = archive.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    Ok(ExperimentResult {
        metrics: ExperimentMetrics {
            schema_version: 1,
            engine_version: env!("CARGO_PKG_VERSION"),
            spec,
            samples,
            min_population,
            first_zero_tick,
            starting_founders: founders.len(),
            final_founders,
            final_tick: app.age,
            final_fingerprint: format!("{hash:016x}"),
        },
        archive,
    })
}

/// Run independent worlds using bounded scoped workers. The output order is
/// exactly the input order, never completion order. No world touches another
/// world's RNG, application state, or save path.
pub fn sweep(specs: Vec<ExperimentSpec>, workers: usize) -> Result<Vec<ExperimentResult>> {
    ensure!(
        (1..=MAX_TRIALS).contains(&specs.len()),
        "sweep must contain 1..={MAX_TRIALS} worlds"
    );
    ensure!(
        (1..=MAX_WORKERS).contains(&workers),
        "worker count must be 1..={MAX_WORKERS}"
    );
    for (i, spec) in specs.iter().enumerate() {
        spec.validate()
            .with_context(|| format!("invalid trial {}", i + 1))?;
    }
    ensure!(
        specs.iter().map(|s| s.steps).sum::<u64>() <= MAX_STEPS_TOTAL,
        "sweep exceeds {MAX_STEPS_TOTAL} total ticks"
    );
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::sync_channel(workers);
        let mut threads = Vec::new();
        let mut slots: Vec<_> = (0..specs.len()).map(|_| None).collect();
        let mut archive_bytes = 0;
        let mut issue = None;
        for worker in 0..workers.min(specs.len()) {
            let (tx, specs, next, stop) = (tx.clone(), &specs, &next, &stop);
            let thread = std::thread::Builder::new()
                .name(format!("multiverse-{worker}"))
                .spawn_scoped(scope, move || {
                    while !stop.load(Ordering::Relaxed) {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&spec) = specs.get(i) else { break };
                        if tx.send((i, run(spec))).is_err() {
                            break;
                        }
                    }
                });
            match thread {
                Ok(thread) => threads.push(thread),
                Err(err) => {
                    stop.store(true, Ordering::Relaxed);
                    issue = Some(anyhow!(err).context("could not start multiverse worker"));
                    break;
                }
            }
        }
        drop(tx);
        while let Ok((i, result)) = rx.recv() {
            match result {
                Ok(result) if issue.is_none() => {
                    archive_bytes += result.archive.len();
                    if archive_bytes > MAX_ARCHIVE_BYTES_TOTAL {
                        stop.store(true, Ordering::Relaxed);
                        issue = Some(anyhow!(
                            "experiment archives exceed the 128 MiB aggregate buffer limit"
                        ));
                    } else {
                        slots[i] = Some(result);
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    stop.store(true, Ordering::Relaxed);
                    if issue.is_none() {
                        issue = Some(err.context(format!("trial {} failed", i + 1)));
                    }
                }
            }
        }
        for worker in threads {
            if worker.join().is_err() && issue.is_none() {
                issue = Some(anyhow!("multiverse worker unexpectedly stopped"));
            }
        }
        if let Some(err) = issue {
            return Err(err);
        }
        slots
            .into_iter()
            .map(|slot| slot.ok_or_else(|| anyhow!("experiment result missing")))
            .collect()
    })
}

fn scenario_name(scenario: Option<GaiaScenario>) -> &'static str {
    match scenario {
        None => "off",
        Some(GaiaScenario::Temperate) => "Temperate",
        Some(GaiaScenario::Arid) => "Arid",
        Some(GaiaScenario::Estuary) => "Estuary",
    }
}

/// Plain ASCII CSV (fixed schema and no untrusted free-text columns).
pub fn metrics_csv(results: &[ExperimentResult]) -> String {
    let mut csv=String::from(concat!(
        "trial,seed,scenario,width,height,initial_population,morphology,symbiosis,cathedral,tick,population,",
        "initial_founders_alive,classified,species_richness,species_shannon_nats,lineages_born,lineages_died,",
        "remnant_reseed_events,dropped_census_events,bodies,morphology_bonds,differentiated_cells,largest_body,",
        "membrane_cycles,body_segments,tracked_body_lineages,body_ancestry_events,dropped_body_ancestry_events,final_fingerprint\n"
    ));
    for (i, result) in results.iter().enumerate() {
        let cfg = result.metrics.spec;
        for row in &result.metrics.samples {
            let n = row.native;
            writeln!(
                csv,"{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                i+1,cfg.seed,scenario_name(cfg.scenario),cfg.width,cfg.height,cfg.population,cfg.morphology,
                cfg.symbiosis,cfg.cathedral,row.tick,row.population,row.initial_founders_alive,row.classified,
                row.species_richness,row.species_shannon_nats,n.lineages_born,n.lineages_died,n.extinction_events,
                n.dropped_census_events,n.bodies,n.morphology_bonds,n.differentiated_cells,n.largest_body,
                n.membrane_cycles,n.body_segments,n.tracked_body_lineages,n.body_ancestry_events,
                n.dropped_body_ancestry_events,result.metrics.final_fingerprint
            ).expect("writing to String cannot fail");
        }
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(seed: u64) -> ExperimentSpec {
        ExperimentSpec {
            seed,
            steps: 5,
            sample_every: 2,
            population: 48,
            width: 30,
            height: 18,
            scenario: None,
            morphology: false,
            symbiosis: false,
            cathedral: false,
        }
    }

    #[test]
    fn native_serial_and_parallel_worlds_have_identical_bytes_and_order() {
        let trials = vec![spec(223), spec(12), spec(223)];
        let serial = sweep(trials.clone(), 1).unwrap();
        let parallel = sweep(trials, 3).unwrap();
        for (a, b) in serial.iter().zip(&parallel) {
            assert_eq!(a.metrics, b.metrics);
            assert_eq!(a.archive, b.archive);
            assert_eq!(
                a.metrics.samples.iter().map(|s| s.tick).collect::<Vec<_>>(),
                [0, 2, 4, 5]
            );
            assert_eq!(a.metrics.starting_founders, 48);
            assert_eq!(a.metrics.samples[0].initial_founders_alive, 48);
            assert_eq!(App::open_archive_bytes(&a.archive).unwrap().age, 5);
        }
        assert_eq!(
            serial
                .iter()
                .map(|r| r.metrics.spec.seed)
                .collect::<Vec<_>>(),
            [223, 12, 223]
        );
        assert_eq!(parallel[0].archive, parallel[2].archive);
        assert_ne!(parallel[0].archive, parallel[1].archive);
        let csv = metrics_csv(&serial);
        assert_eq!(csv.lines().count(), 13);
        assert!(csv
            .lines()
            .skip(1)
            .all(|line| line.split(',').count() == 29));
    }

    #[test]
    fn paired_climates_share_seed_and_diverge_from_same_starting_roster() {
        let base = spec(1001);
        let arid = ExperimentSpec {
            scenario: Some(GaiaScenario::Arid),
            ..base
        };
        let trials = sweep(vec![base, arid], 2).unwrap();
        let one = &trials[0];
        let two = &trials[1];
        assert_eq!(one.metrics.spec.seed, two.metrics.spec.seed);
        assert_eq!(one.metrics.samples[0], two.metrics.samples[0]);
        assert_ne!(one.metrics.final_fingerprint, two.metrics.final_fingerprint);
        let restored = App::open_archive_bytes(&two.archive).unwrap();
        assert_eq!(restored.gaia_scenario(), Some(GaiaScenario::Arid));
        assert_eq!(restored.gaia_stage().unwrap().tick, 5);
    }

    #[test]
    fn invalid_bounds_and_aggregate_budgets_reject_before_simulation() {
        let original = spec(42);
        assert!(ExperimentSpec {
            width: 23,
            ..original
        }
        .validate()
        .is_err());
        assert!(ExperimentSpec {
            steps: 1024,
            sample_every: 1,
            ..original
        }
        .validate()
        .is_err());
        assert!(ExperimentSpec {
            cathedral: true,
            ..original
        }
        .validate()
        .is_err());
        assert!(sweep(vec![original], 0).is_err());
        assert!(sweep(vec![original; 33], 1).is_err());
        let large = ExperimentSpec {
            steps: 40_000,
            sample_every: 200,
            ..original
        };
        assert!(sweep(vec![large; 3], 2).is_err());
    }
}

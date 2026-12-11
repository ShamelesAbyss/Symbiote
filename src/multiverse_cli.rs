//! Headless reproducible experiment entrypoint; never opens the terminal or
//! writes to the ordinary ecosystem save.

use crate::{
    gaia::GaiaScenario,
    multiverse::{self, ExperimentResult, ExperimentSpec},
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    ffi::{OsStr, OsString},
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

const MAX_SWEEP_ITEMS: usize = 32;

const USAGE: &str = "symbiote experiment run --seed N --steps N --output NEW_DIR \
[--population N] [--width N] [--height N] [--every N] [--scenario off|temperate|arid|estuary] \
[--morphology] [--symbiosis] [--cathedral]\nsymbiote experiment sweep --seeds N,N \
--scenarios temperate,arid --steps N --output NEW_DIR [--workers N] [shared run options]\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Run,
    Sweep,
}

struct Plan {
    mode: Mode,
    output: PathBuf,
    workers: usize,
    specs: Vec<ExperimentSpec>,
}

pub(crate) fn dispatch(args: &[OsString]) -> Result<()> {
    if args.len() == 1 && matches!(args[0].to_str(), Some("--help" | "-h")) {
        print!("{USAGE}");
        return Ok(());
    }

    let plan = parse(args)?;
    preflight(&plan.output)?;
    let results = match plan.mode {
        Mode::Run => vec![multiverse::run(plan.specs[0])?],
        Mode::Sweep => multiverse::sweep(plan.specs.clone(), plan.workers)?,
    };
    ensure!(
        results.len() == plan.specs.len(),
        "experiment returned an incomplete result set"
    );
    ensure!(
        results
            .iter()
            .zip(&plan.specs)
            .all(|(r, s)| r.metrics.spec == *s),
        "experiment results returned in unexpected specification order"
    );
    write_results(&plan, &results)?;
    println!(
        "completed {} independent world(s): {}",
        results.len(),
        plan.output.display()
    );
    Ok(())
}

fn parse(args: &[OsString]) -> Result<Plan> {
    let mode = match args.first().and_then(|s| s.to_str()) {
        Some("run") => Mode::Run,
        Some("sweep") => Mode::Sweep,
        _ => bail!("expected experiment run or sweep\n{USAGE}"),
    };
    let mut args = args[1..].iter();
    let mut seen = BTreeSet::new();
    let mut steps: Option<u64> = None;
    let mut every: Option<u64> = None;
    let mut population = 256;
    let mut width = 64;
    let mut height = 36;
    let mut workers = 1;
    let mut seeds = Vec::new();
    let mut scenarios = Vec::new();
    let mut output = None;
    let mut morphology = false;
    let mut symbiosis = false;
    let mut cathedral = false;
    while let Some(option) = args.next() {
        let Some(option) = option.to_str() else {
            bail!("experiment options must be valid text");
        };
        ensure!(seen.insert(option), "duplicate experiment option: {option}");
        let mut value = || {
            args.next()
                .ok_or_else(|| anyhow!("missing value for {option}"))
        };
        match option {
            "--seed" if mode == Mode::Run => seeds.push(number(value()?, option)?),
            "--seeds" if mode == Mode::Sweep => {
                for token in comma_list(value()?, option)? {
                    let seed = number(OsStr::new(token), option)?;
                    ensure!(!seeds.contains(&seed), "duplicate seed: {seed}");
                    seeds.push(seed);
                }
            }
            "--scenario" if mode == Mode::Run => scenarios.push(scenario(value()?)?),
            "--scenarios" if mode == Mode::Sweep => {
                for token in comma_list(value()?, option)? {
                    let scenario = scenario(OsStr::new(token))?;
                    ensure!(
                        !scenarios.contains(&scenario),
                        "duplicate Gaia scenario: {token}"
                    );
                    scenarios.push(scenario);
                }
            }
            "--steps" => steps = Some(number(value()?, option)?),
            "--every" => every = Some(number(value()?, option)?),
            "--population" => population = number(value()?, option)?,
            "--width" => width = number(value()?, option)?,
            "--height" => height = number(value()?, option)?,
            "--workers" if mode == Mode::Sweep => workers = number(value()?, option)?,
            "--output" => output = Some(PathBuf::from(value()?)),
            "--morphology" => morphology = true,
            "--symbiosis" => symbiosis = true,
            "--cathedral" => cathedral = true,
            _ => bail!("unsupported option for {mode:?}: {option}"),
        }
    }
    let steps = steps.ok_or_else(|| anyhow!("--steps is required"))?;
    ensure!(steps > 0, "--steps must be positive");
    let sample_every = every.unwrap_or_else(|| steps.div_ceil(100));
    ensure!(
        (1..=steps).contains(&sample_every),
        "--every must be between 1 and --steps"
    );
    ensure!((1..=8).contains(&workers), "--workers must be 1–8");
    ensure!(
        steps.div_ceil(sample_every) < 512,
        "increase --every to keep at most 512 samples"
    );
    ensure!(
        !seeds.is_empty(),
        "--seed is required for run; --seeds for sweep"
    );
    ensure!(
        !cathedral || morphology,
        "--cathedral also requires --morphology"
    );
    if scenarios.is_empty() {
        ensure!(mode == Mode::Run, "--scenarios is required for sweep");
        scenarios.push(None);
    }
    ensure!(
        seeds.len().saturating_mul(scenarios.len()) <= MAX_SWEEP_ITEMS,
        "CLI limits a sweep to {MAX_SWEEP_ITEMS} worlds"
    );
    let output = output.ok_or_else(|| anyhow!("--output is required"))?;
    let mut specs = Vec::with_capacity(seeds.len() * scenarios.len());
    for seed in seeds {
        for &scenario in &scenarios {
            specs.push(ExperimentSpec {
                seed,
                steps,
                sample_every,
                population,
                width,
                height,
                scenario,
                morphology,
                symbiosis,
                cathedral,
            });
        }
    }
    Ok(Plan {
        mode,
        output,
        workers,
        specs,
    })
}

fn comma_list<'a>(value: &'a OsStr, option: &str) -> Result<Vec<&'a str>> {
    let value = value
        .to_str()
        .ok_or_else(|| anyhow!("invalid list for {option}"))?;
    let items: Vec<_> = value.split(',').take(MAX_SWEEP_ITEMS + 1).collect();
    ensure!(
        items.len() <= MAX_SWEEP_ITEMS && items.iter().all(|v| !v.is_empty()),
        "invalid or oversized list for {option}"
    );
    Ok(items)
}

fn number<T: std::str::FromStr>(value: &OsStr, option: &str) -> Result<T> {
    value
        .to_str()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| anyhow!("invalid numeric value for {option}"))
}

fn scenario(value: &OsStr) -> Result<Option<GaiaScenario>> {
    match value.to_str() {
        Some("off") => Ok(None),
        Some("temperate") => Ok(Some(GaiaScenario::Temperate)),
        Some("arid") => Ok(Some(GaiaScenario::Arid)),
        Some("estuary") => Ok(Some(GaiaScenario::Estuary)),
        _ => bail!("scenario must be off, temperate, arid, or estuary"),
    }
}

fn scenario_label(scenario: Option<GaiaScenario>) -> &'static str {
    match scenario {
        None => "off",
        Some(GaiaScenario::Temperate) => "temperate",
        Some(GaiaScenario::Arid) => "arid",
        Some(GaiaScenario::Estuary) => "estuary",
    }
}

fn preflight(output: &Path) -> Result<()> {
    ensure!(
        output.file_name().is_some(),
        "--output must name a new directory"
    );
    match fs::symlink_metadata(output) {
        Ok(_) => bail!("experiment output already exists: {}", output.display()),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    ensure!(
        parent.is_dir(),
        "experiment output parent directory does not exist: {}",
        parent.display()
    );
    let resolved = parent.canonicalize()?.join(output.file_name().unwrap());
    let live_memory = std::env::current_dir()?.canonicalize()?.join("memory");
    let live_memory = live_memory.canonicalize().unwrap_or(live_memory);
    ensure!(
        !resolved.starts_with(live_memory),
        "experiment output must not be the live memory directory or a descendant"
    );
    Ok(())
}

#[derive(Serialize)]
struct Report<'a> {
    schema_version: u32,
    mode: Mode,
    workers: usize,
    runs: Vec<ReportRun<'a>>,
}

#[derive(Serialize)]
struct ReportRun<'a> {
    snapshot: String,
    metrics: &'a multiverse::ExperimentMetrics,
}

fn write_results(plan: &Plan, results: &[ExperimentResult]) -> Result<()> {
    ensure!(
        results.iter().all(|result| !result.archive.is_empty()),
        "experiment returned an empty archive"
    );
    fs::create_dir(&plan.output)
        .with_context(|| format!("reserving new output dir {}", plan.output.display()))?;
    let mut runs = Vec::with_capacity(results.len());
    for (index, (spec, result)) in plan.specs.iter().zip(results).enumerate() {
        let snapshot = format!(
            "world-{index:04}-seed-{}-{}.json",
            spec.seed,
            scenario_label(spec.scenario)
        );
        write_new(&plan.output.join(&snapshot), &result.archive)?;
        runs.push(ReportRun {
            snapshot,
            metrics: &result.metrics,
        });
    }
    write_new(
        &plan.output.join("metrics.csv"),
        multiverse::metrics_csv(results).as_bytes(),
    )?;
    // The completion report is the final file, and is atomically published.
    let report = serde_json::to_vec_pretty(&Report {
        schema_version: 1,
        mode: plan.mode,
        workers: plan.workers,
        runs,
    })?;
    let stage = plan.output.join(".report.stage");
    write_new(&stage, &report)?;
    fs::hard_link(&stage, plan.output.join("report.json"))
        .context("publishing final experiment report")?;
    let _ = fs::remove_file(&stage);
    Ok(())
}

fn write_new(path: &Path, contents: &[u8]) -> Result<()> {
    let run = || -> Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        file.write_all(contents)?;
        file.sync_all()?;
        Ok(())
    };
    run().with_context(|| format!("writing new experiment file {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(input: &[&str]) -> Vec<OsString> {
        input.iter().map(|&value| OsString::from(value)).collect()
    }

    #[test]
    fn sweep_forms_the_ordered_seed_scenario_cross_product() {
        let plan = parse(&options(&[
            "sweep",
            "--seeds",
            "9,3",
            "--scenarios",
            "estuary,off",
            "--steps",
            "20",
            "--every",
            "5",
            "--workers",
            "2",
            "--output",
            "new-worlds",
        ]))
        .unwrap();
        let pair: Vec<_> = plan.specs.iter().map(|s| (s.seed, s.scenario)).collect();
        assert_eq!(
            pair,
            vec![
                (9, Some(GaiaScenario::Estuary)),
                (9, None),
                (3, Some(GaiaScenario::Estuary)),
                (3, None),
            ]
        );
        assert_eq!(plan.workers, 2);
        assert!(plan.specs.iter().all(|s| s.sample_every == 5));
    }

    #[test]
    fn validates_cli_before_launching_worlds() {
        for input in [
            vec!["run", "--steps", "2", "--output", "x"],
            vec![
                "run", "--seed", "4", "--steps", "2", "--every", "3", "--output", "x",
            ],
            vec![
                "sweep",
                "--seeds",
                "1,1",
                "--scenarios",
                "off",
                "--steps",
                "5",
                "--output",
                "x",
            ],
            vec![
                "run",
                "--seed",
                "4",
                "--steps",
                "2",
                "--cathedral",
                "--output",
                "x",
            ],
        ] {
            assert!(parse(&options(&input)).is_err());
        }
    }

    #[test]
    fn headless_run_writes_reports_and_never_replaces_an_existing_run() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "symbiote-headless-test-{}-{nonce}",
            std::process::id()
        ));
        let mut args = options(&[
            "run",
            "--seed",
            "7",
            "--steps",
            "2",
            "--population",
            "16",
            "--width",
            "24",
            "--height",
            "12",
            "--output",
        ]);
        args.push(dir.as_os_str().to_owned());
        dispatch(&args).unwrap();
        let report = fs::read(dir.join("report.json")).unwrap();
        let document: serde_json::Value = serde_json::from_slice(&report).unwrap();
        assert_eq!(
            document["runs"][0]["snapshot"],
            "world-0000-seed-7-off.json"
        );
        assert!(dir.join("world-0000-seed-7-off.json").is_file());
        assert!(fs::read_to_string(dir.join("metrics.csv"))
            .unwrap()
            .contains("seed"));
        assert!(dispatch(&args).is_err());
        assert_eq!(fs::read(dir.join("report.json")).unwrap(), report);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn existing_directory_is_never_an_output_target() {
        assert!(preflight(&std::env::temp_dir()).is_err());
    }
}

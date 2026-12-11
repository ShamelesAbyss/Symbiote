//! Archive commands run without claiming terminal modes or changing the current world.
use crate::{app::App, named_archives};
use anyhow::{anyhow, bail, Result};
use std::{ffi::OsString, path::Path};

const DIR: &str = "memory/chronicle/archives";
const USAGE: &str = "Usage: symbiote [--benchmark SEED POPULATION STEPS | --benchmark-reference SEED POPULATION STEPS | --seed U64 | archive list | archive history [NAME] | archive inspect [NAME] --output PATH [--entity ID] | archive save NAME | archive open NAME | archive import NAME SOURCE | archive export NAME DESTINATION]\nSeeded and named-archive sessions are read-only; the default world is never replaced.\nObservatory: b Braille, p palette, h high contrast, f habitat fullscreen, v minimap, i inspector, Tab/Shift+Tab select, Enter follow, Esc clear, [/] or wheel zoom.";

pub enum Launch {
    Default,
    Seed(u64),
    Named(Box<App>),
}

fn text(arg: &OsString) -> Result<&str> {
    arg.to_str()
        .ok_or_else(|| anyhow!("archive commands and names must be valid UTF-8"))
}

struct InspectArgs<'a> {
    label: Option<&'a str>,
    destination: &'a Path,
    entity: Option<u64>,
}

fn inspect_args(args: &[OsString]) -> Result<InspectArgs<'_>> {
    let mut args = args.iter().peekable();
    let label = if let Some(arg) = args
        .peek()
        .copied()
        .filter(|arg| !arg.to_string_lossy().starts_with('-'))
    {
        let label = text(arg)?;
        args.next();
        Some(label)
    } else {
        None
    };
    let mut destination = None;
    let mut entity = None;
    while let Some(flag) = args.next() {
        match text(flag)? {
            "--output" if destination.is_none() => {
                destination = Some(Path::new(
                    args.next()
                        .filter(|arg| !arg.to_string_lossy().starts_with("--"))
                        .ok_or_else(|| anyhow!("--output requires a new file path"))?,
                ));
            }
            "--entity" if entity.is_none() => {
                let raw = args
                    .next()
                    .ok_or_else(|| anyhow!("--entity requires a positive entity ID"))?;
                let n = text(raw)?
                    .parse::<u64>()
                    .map_err(|_| anyhow!("--entity requires a positive entity ID"))?;
                if n == 0 {
                    bail!("--entity requires a positive entity ID");
                }
                entity = Some(n);
            }
            other => bail!("unexpected or repeated archive inspect option {other:?}"),
        }
    }
    let destination =
        destination.ok_or_else(|| anyhow!("archive inspect requires --output PATH"))?;
    Ok(InspectArgs {
        label,
        destination,
        entity,
    })
}

fn inspect_archive(root: &Path, args: &[OsString]) -> Result<()> {
    let options = inspect_args(args)?;
    let app = if let Some(label) = options.label {
        let loaded = named_archives::load(root, label, App::open_archive_bytes)?
            .ok_or_else(|| anyhow!("archive {label:?} was not found"))?;
        if !loaded.warnings.is_empty() {
            bail!(
                "archive requires explicit recovery before inspection export: {}",
                loaded.warnings.join("; ")
            );
        }
        loaded.value
    } else {
        App::open_archive_bytes(&App::current_archive_bytes()?)?
    };
    let report = app.observatory_export(options.entity)?;
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    if bytes.len() > 2 * 1024 * 1024 {
        bail!("inspection report exceeds the 2 MiB limit");
    }
    named_archives::publish_export(options.destination, &bytes)?;
    println!(
        "Exported a read-only observatory snapshot (tick {}).",
        app.age
    );
    Ok(())
}

pub fn dispatch(args: &[OsString]) -> Result<Option<Launch>> {
    match args {
        [] => return Ok(Some(Launch::Default)),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return Ok(None);
        }
        [flag, seed, population, steps]
            if flag == "--benchmark" || flag == "--benchmark-reference" =>
        {
            crate::velocity_profile::run(
                text(seed)?.parse()?,
                text(population)?.parse()?,
                text(steps)?.parse()?,
                flag == "--benchmark-reference",
            )?;
            return Ok(None);
        }
        [flag, value] if flag == "--seed" => {
            let seed = text(value)?.parse::<u64>()?;
            return Ok(Some(Launch::Seed(seed)));
        }
        [head, sub, rest @ ..] if head == "archive" => {
            let root = Path::new(DIR);
            match (text(sub)?, rest) {
                ("list", []) => {
                    for label in named_archives::list(root)? {
                        println!("{label}");
                    }
                }
                ("inspect", arguments) => inspect_archive(root, arguments)?,
                ("history", []) => App::print_current_history()?,
                ("history", [label]) => {
                    let label = text(label)?;
                    let loaded = named_archives::load(root, label, App::open_archive_bytes)?
                        .ok_or_else(|| anyhow!("archive {label:?} was not found"))?;
                    for warning in loaded.warnings {
                        eprintln!("{warning}");
                    }
                    loaded.value.print_history()?;
                }
                ("save", [label]) => {
                    let bytes = App::current_archive_bytes()?;
                    let path =
                        named_archives::create(root, text(label)?, &bytes, App::verify_archive)?;
                    println!("Archived current save as {}.", path.display());
                }
                ("open", [label]) => {
                    let label = text(label)?;
                    let loaded = named_archives::load(root, label, App::open_archive_bytes)?
                        .ok_or_else(|| anyhow!("archive {label:?} was not found"))?;
                    for warning in loaded.warnings {
                        eprintln!("{warning}");
                    }
                    return Ok(Some(Launch::Named(Box::new(loaded.value))));
                }
                ("import", [label, source]) => {
                    let path = named_archives::import(
                        root,
                        text(label)?,
                        Path::new(source),
                        App::verify_archive,
                    )?;
                    println!("Imported archive {}.", path.display());
                }
                ("export", [label, destination]) => {
                    named_archives::export(
                        root,
                        text(label)?,
                        Path::new(destination),
                        App::verify_archive,
                    )?;
                    println!("Exported archive.");
                }
                _ => bail!("{USAGE}"),
            }
        }
        _ => bail!("{USAGE}"),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(raw: &[&str]) -> Vec<OsString> {
        raw.iter().map(OsString::from).collect()
    }

    #[test]
    fn inspect_requires_new_destination_and_positive_entity() {
        let a = args(&["native-pond", "--entity", "37", "--output", "pond.json"]);
        let parsed = inspect_args(&a).unwrap();
        assert_eq!(parsed.label, Some("native-pond"));
        assert_eq!(parsed.entity, Some(37));
        assert_eq!(parsed.destination, Path::new("pond.json"));

        let a = args(&["--output", "current.json"]);
        assert_eq!(inspect_args(&a).unwrap().label, None);
        for malformed in [
            vec!["--entity", "1"],
            vec!["--output", "--entity", "1"],
            vec!["--output", "a", "--output", "b"],
            vec!["--output", "a", "--entity", "0"],
            vec!["--output", "a", "--entity", "none"],
            vec!["--output", "a", "--entity", "1", "--entity", "2"],
        ] {
            assert!(inspect_args(&args(&malformed)).is_err(), "{malformed:?}");
        }
    }

    #[test]
    fn inspect_export_never_overwrites_and_does_not_modify_named_world() {
        use std::{
            fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("symbiote-observe-{}-{unique}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let slot_root = root.join("archives");
        let bytes = App::test_archive_fixture();
        let original =
            named_archives::create(&slot_root, "known", &bytes, App::verify_archive).unwrap();
        let destination = root.join("snapshot.json");
        let options = vec![
            "known".into(),
            "--entity".into(),
            "1".into(),
            "--output".into(),
            destination.clone().into_os_string(),
        ];
        inspect_archive(&slot_root, &options).unwrap();
        let export = fs::read(&destination).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&export).unwrap();
        assert_eq!(report["samples"].as_array().unwrap().len(), 1);
        assert_eq!(report["selected"]["id"], 1);
        assert!(inspect_archive(&slot_root, &options).is_err());
        assert_eq!(fs::read(&destination).unwrap(), export);
        assert_eq!(fs::read(original).unwrap(), bytes);
        fs::remove_dir_all(root).unwrap();
    }
}

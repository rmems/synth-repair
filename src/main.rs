use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use clap::{Arg, ArgMatches, Command, value_parser};

mod replay;

const ORIGINAL: &str = include_str!("../fixtures/priority_sort.py");
const STABLE: &str = "return sorted(items, key=lambda item: item[0])";
const PROGRAM_ID: &str = "synth-repair-priority-sort-v1";
const SPLIT: &str = "pilot_replay";
const PARTIAL: &str = concat!(
    "items = list(items)\n    ",
    "first_priority = min((item[0] for item in items), default=None)\n",
    "    return sorted(items, key=lambda item: ",
    "(item[0], \"\" if item[0] == first_priority else item[1]))",
);

fn broken_edit(seed: u64) -> &'static str {
    if seed % 2 == 0 {
        "return sorted(items, key=lambda item: (item[0], item[1]))"
    } else {
        "return sorted(items, key=lambda item: item[:2])"
    }
}

fn edit(replacement: &str) -> String {
    assert_eq!(ORIGINAL.matches(STABLE).count(), 1);
    ORIGINAL.replacen(STABLE, replacement, 1)
}

fn assemble(seed: u64, output: &Path) -> io::Result<()> {
    // A new directory avoids mixing evidence from different runs.
    fs::create_dir(output)?;
    let broken = edit(broken_edit(seed));
    let partial = edit(PARTIAL);
    for (name, source) in [
        ("broken.py", broken.as_str()),
        ("partial.py", partial.as_str()),
        ("repaired.py", ORIGINAL),
    ] {
        fs::write(output.join(name), source)?;
    }
    let manifest = format!(
        concat!(
            "{{\"program_id\":\"{}\",\"split\":\"{}\",\"seed\":{},",
            "\"expected\":{{\"broken\":[false,false],",
            "\"partial\":[true,false],\"repaired\":[true,true]}}}}\n"
        ),
        PROGRAM_ID, SPLIT, seed,
    );
    fs::write(output.join("manifest.json"), manifest)
}

fn path_arg(name: &'static str) -> Arg {
    Arg::new(name)
        .required(true)
        .value_parser(value_parser!(PathBuf))
}

fn output_path(matches: &ArgMatches) -> &Path {
    matches
        .get_one::<PathBuf>("output")
        .expect("required output")
}

fn cli() -> Command {
    Command::new("synth-repair")
        .subcommand_negates_reqs(true)
        .args_conflicts_with_subcommands(true)
        .arg(
            Arg::new("seed")
                .required(true)
                .value_parser(value_parser!(u64)),
        )
        .arg(path_arg("output"))
        .subcommand(Command::new("replay").arg(path_arg("output")))
        .subcommand(
            Command::new("factory-replay")
                .arg(path_arg("factory"))
                .arg(path_arg("output")),
        )
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = cli().get_matches();
    match args.subcommand() {
        Some(("replay", command)) => replay::offline(output_path(command))?,
        Some(("factory-replay", command)) => {
            let factory = command
                .get_one::<PathBuf>("factory")
                .expect("required checkout");
            replay::factory(factory, output_path(command))?;
        }
        None => {
            let seed = args.get_one::<u64>("seed").expect("required seed");
            assemble(*seed, output_path(&args))?;
        }
        _ => unreachable!("known subcommands"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn cli_preserves_non_unicode_output_paths() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let output = OsString::from_vec(b"output-\xff".to_vec());
        let args = cli()
            .try_get_matches_from([
                OsString::from("synth-repair"),
                OsString::from("42"),
                output.clone(),
            ])
            .unwrap();
        assert_eq!(output_path(&args).as_os_str(), output);
        let args = cli()
            .try_get_matches_from([
                OsString::from("synth-repair"),
                OsString::from("replay"),
                output.clone(),
            ])
            .unwrap();
        assert_eq!(
            output_path(args.subcommand_matches("replay").unwrap()).as_os_str(),
            output
        );
    }

    #[test]
    fn both_seed_paths_change_one_sort_key() {
        for seed in [0, 1, u64::MAX] {
            let broken = edit(broken_edit(seed));
            assert_ne!(broken, ORIGINAL);
            assert_eq!(broken.replacen(broken_edit(seed), STABLE, 1), ORIGINAL);
        }
        assert_ne!(broken_edit(0), broken_edit(1));
    }
}

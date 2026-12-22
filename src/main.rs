use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let usage = "usage: synth-repair <u64 seed> <new output directory>";
    let seed = args.next().ok_or(usage)?;
    let output = PathBuf::from(args.next().ok_or(usage)?);
    if args.next().is_some() {
        return Err(usage.into());
    }
    assemble(seed.to_str().ok_or(usage)?.parse()?, &output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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

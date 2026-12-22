use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::assemble;

const FACTORY_REVISION: &str = "db679c2785958aefe85ecf2042da043cf78a9253";

pub(super) fn offline(root: &Path) -> io::Result<()> {
    std::fs::create_dir(root)?;
    for seed in [42, 43] {
        for repeat in ['a', 'b'] {
            assemble(seed, &root.join(format!("{seed}-{repeat}")))?;
        }
    }

    let mut python = if cfg!(windows) {
        let mut launcher = Command::new("py");
        launcher.arg("-3");
        launcher
    } else {
        Command::new("python3")
    };
    verify(&mut python, include_str!("../tests/replay.py"), root, None)
}

pub(super) fn factory(checkout: &Path, output: &Path) -> io::Result<()> {
    let checkout = checkout.canonicalize()?;
    verify_factory_checkout(&checkout)?;
    let snapshot = git_checkout_output(&checkout, &["archive", "--format=zip", FACTORY_REVISION])?;
    assemble(42, output)?;
    verify(
        &mut Command::new("python3.15"),
        include_str!("../tests/factory_gate.py"),
        output,
        Some(&snapshot),
    )
}

fn verify(
    python: &mut Command,
    script: &str,
    output: &Path,
    snapshot: Option<&[u8]>,
) -> io::Result<()> {
    let mut child = python
        .args(["-I", "-O", "-c", script])
        .arg(output)
        .stdin(if snapshot.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()?;
    let write_result = match snapshot {
        Some(bytes) => child.stdin.take().expect("piped stdin").write_all(bytes),
        None => Ok(()),
    };
    let status = child.wait()?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "Replay verifier exited with {status}"
        )));
    }
    write_result
}

fn git_checkout_output(checkout: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
    let mut git = Command::new("git");
    // Inspect this checkout even when invoked from a Git hook or another worktree.
    for (key, _) in env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            git.env_remove(key);
        }
    }
    let output = git
        .args(["--no-replace-objects", "-C"])
        .arg(checkout)
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "Cannot inspect Factory checkout: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

fn verify_factory_checkout(checkout: &Path) -> io::Result<()> {
    let revision = git_checkout_output(checkout, &["rev-parse", "HEAD"])?;
    if String::from_utf8_lossy(&revision).trim() != FACTORY_REVISION {
        return Err(io::Error::other(format!(
            "Factory must be checked out at {FACTORY_REVISION}"
        )));
    }
    let status = git_checkout_output(
        checkout,
        &["status", "--porcelain", "--untracked-files=all"],
    )?;
    if !status.is_empty() {
        return Err(io::Error::other(format!(
            "Factory checkout must be clean:\n{}",
            String::from_utf8_lossy(&status)
        )));
    }
    Ok(())
}

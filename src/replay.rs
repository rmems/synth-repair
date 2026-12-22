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
    let snapshot = factory_snapshot(&checkout)?;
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
    let null_device = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let output = git
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null_device)
        .env("GIT_ATTR_NOSYSTEM", "1")
        .args(["--no-replace-objects", "-c"])
        .arg(format!("core.attributesFile={null_device}"))
        .arg("-C")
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

fn factory_snapshot(checkout: &Path) -> io::Result<Vec<u8>> {
    let revision = git_checkout_output(checkout, &["rev-parse", "HEAD"])?;
    if String::from_utf8_lossy(&revision).trim() != FACTORY_REVISION {
        return Err(io::Error::other(format!(
            "Factory must be checked out at {FACTORY_REVISION}"
        )));
    }

    // Share object data only. The source repository's config, refs, index,
    // worktree and local export attributes never participate in the archive.
    let objects = factory_object_directory(checkout)?;
    let snapshot_repo = private_snapshot_repository()?;
    git_checkout_output(snapshot_repo.path(), &["init", "--bare", "--template="])?;
    let alternates = snapshot_repo.path().join("objects/info/alternates");
    std::fs::write(alternates, objects)?;
    git_checkout_output(
        snapshot_repo.path(),
        &["archive", "--format=zip", FACTORY_REVISION],
    )
}

fn factory_object_directory(checkout: &Path) -> io::Result<Vec<u8>> {
    let objects = git_checkout_output(
        checkout,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "objects",
        ],
    )?;
    let path = objects.strip_suffix(b"\n").unwrap_or(&objects);
    if path.is_empty() || path.contains(&b'\n') {
        return Err(io::Error::other(
            "Unsupported Factory object directory path",
        ));
    }
    Ok(objects)
}

fn private_snapshot_repository() -> io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("synth-factory-git-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder.tempdir()
}

#[cfg(all(test, unix))]
mod tests {
    use super::private_snapshot_repository;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn snapshot_repository_is_owner_only() {
        let directory = private_snapshot_repository().unwrap();
        let mode = directory.path().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}

use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::assemble;

const FACTORY_REVISION: &str = "db679c2785958aefe85ecf2042da043cf78a9253";

pub(super) fn offline(output: &Path) -> io::Result<()> {
    let staging = private_directory()?;
    let root = staging.path();
    for seed in [42, 43] {
        for repeat in ['a', 'b'] {
            assemble(seed, &root.join(format!("{seed}-{repeat}")))?;
        }
    }

    verify(
        &mut Command::new("python3"),
        include_str!("../tests/replay.py"),
        root,
        None,
    )?;
    publish(root, output)
}

pub(super) fn factory(checkout: &Path, output: &Path) -> io::Result<()> {
    let staging = private_directory()?;
    let checkout = checkout.canonicalize()?;
    let snapshot = factory_snapshot(&checkout)?;
    let artifacts = staging.path().join("artifacts");
    assemble(42, &artifacts)?;
    verify(
        Command::new("python3.15").env("TMPDIR", staging.path()),
        include_str!("../tests/factory_gate.py"),
        &artifacts,
        Some(&snapshot),
    )?;
    publish(&artifacts, output)
}

fn publish(source: &Path, output: &Path) -> io::Result<()> {
    std::fs::create_dir(output)?;
    publish_contents(source, output).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Incomplete replay output at {}: {error}. Remove it or choose a new output directory.",
                output.display()
            ),
        )
    })
}

fn publish_contents(source: &Path, output: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        publish_entry(&entry, output)?;
    }
    Ok(())
}

fn publish_entry(entry: &std::fs::DirEntry, output: &Path) -> io::Result<()> {
    let destination = output.join(entry.file_name());
    if entry.file_type()?.is_dir() {
        std::fs::create_dir(&destination)?;
        publish_contents(&entry.path(), &destination)
    } else {
        publish_file(&entry.path(), &destination)
    }
}

fn publish_file(source: &Path, destination: &Path) -> io::Result<()> {
    let mut input = std::fs::File::open(source)?;
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    io::copy(&mut input, &mut output)?;
    Ok(())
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
            [output.stderr.as_slice(), output.stdout.as_slice()]
                .map(|bytes| String::from_utf8_lossy(bytes))
                .join("\n")
                .trim()
        )));
    }
    Ok(output.stdout)
}

fn verify_factory_revision(checkout: &Path) -> io::Result<()> {
    let revision = git_checkout_output(checkout, &["rev-parse", "HEAD"])?;
    if String::from_utf8_lossy(&revision).trim() != FACTORY_REVISION {
        return Err(io::Error::other(format!(
            "Factory must be checked out at {FACTORY_REVISION}"
        )));
    }

    let shallow = git_checkout_output(checkout, &["rev-parse", "--is-shallow-repository"])?;
    if shallow != b"false\n" {
        return Err(io::Error::other(
            "Factory replay requires a full-history checkout",
        ));
    }
    Ok(())
}

fn factory_snapshot(checkout: &Path) -> io::Result<Vec<u8>> {
    verify_factory_revision(checkout)?;
    let snapshot_repo = private_directory()?;
    copy_and_verify_objects(checkout, snapshot_repo.path())?;
    git_checkout_output(
        snapshot_repo.path(),
        &["archive", "--format=zip", FACTORY_REVISION],
    )
}

fn copy_and_verify_objects(checkout: &Path, snapshot: &Path) -> io::Result<()> {
    git_checkout_output(snapshot, &["init", "--bare", "--template="])?;
    let alternates = snapshot.join("objects/info/alternates");
    std::fs::write(&alternates, factory_object_directory(checkout)?)?;
    git_checkout_output(
        snapshot,
        &["update-ref", "refs/heads/replay", FACTORY_REVISION],
    )?;
    git_checkout_output(snapshot, &["repack", "-a", "-d"])?;
    std::fs::remove_file(alternates)?;
    git_checkout_output(
        snapshot,
        &["fsck", "--strict", "--no-dangling", FACTORY_REVISION],
    )?;
    Ok(())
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

#[cfg(unix)]
fn private_directory() -> io::Result<tempfile::TempDir> {
    use std::os::unix::fs::PermissionsExt;

    tempfile::Builder::new()
        .prefix("synth-repair-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(protected_temp_parent()?)
}

#[cfg(not(unix))]
fn private_directory() -> io::Result<tempfile::TempDir> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Replay requires protected Unix staging. On Windows, run replay in WSL.",
    ))
}

#[cfg(unix)]
fn protected_temp_parent() -> io::Result<std::path::PathBuf> {
    let parent = Path::new("/tmp").canonicalize()?;
    for ancestor in parent.ancestors().skip(1) {
        verify_staging_ancestor(ancestor)?;
    }
    verify_staging_parent(&parent)?;
    Ok(parent)
}

#[cfg(unix)]
fn verify_staging_parent(parent: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;

    let metadata = parent.metadata()?;
    let mode = metadata.mode();
    if !metadata.is_dir() || metadata.uid() != 0 {
        return Err(io::Error::other(
            "Replay requires a root-owned /tmp directory",
        ));
    }
    if mode & 0o022 != 0 && mode & 0o1000 == 0 {
        return Err(io::Error::other("Shared /tmp must have the sticky bit set"));
    }
    Ok(())
}

#[cfg(unix)]
fn verify_staging_ancestor(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;

    let metadata = path.metadata()?;
    if metadata.uid() != 0 || metadata.mode() & 0o022 != 0 {
        return Err(io::Error::other(format!(
            "Replay requires protected /tmp ancestors: {}",
            path.display()
        )));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::{private_directory, publish};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn publish_reports_incomplete_output() {
        let directory = private_directory().unwrap();
        let output = directory.path().join("output");
        let error = publish(&directory.path().join("missing"), &output).unwrap_err();
        assert!(output.is_dir());
        assert!(error.to_string().contains("Incomplete replay output"));
    }

    #[test]
    fn snapshot_repository_is_owner_only() {
        let directory = private_directory().unwrap();
        let mode = directory.path().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}

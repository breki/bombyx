use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context, Result, anyhow, ensure};
use bombyx::update::{self, asset};
use rustbase_updater::outcome::Outcome;
use rustbase_updater::{App, Backend, Release, State, storage};
use tempfile::{NamedTempFile, TempDir};

use super::{Ran, fetch_verified, ran_ok, run_id, target_dir};

const POLICY: &str = "ssh-release-tag-and-sha256-v1";
const RECOVERY: &str = if cfg!(windows) {
    "bombyx-recovery.exe"
} else {
    "bombyx-recovery"
};

struct Bombyx;

impl App for Bombyx {
    type Policy = String;
    const ADAPTER: &'static str = "bombyx-binary-v1";
    const USAGE: &'static str = "bombyx self-update [--retry TAG]";
}

fn build_identity() -> Result<Release> {
    let commit = option_env!("BOMBYX_RELEASE_COMMIT")
        .context("this binary has no official release identity")?;
    Release::new(&format!("v{}", update::CURRENT), commit)
        .map_err(|e| anyhow!(e))
}

pub(super) fn print_identity() -> Result<Ran> {
    let release = build_identity()?;
    println!("{} {}", release.tag(), release.commit());
    Ok(Ran::Ok)
}

pub(super) fn dispatch(dry_run: bool, retry: Option<&str>) -> Result<Ran> {
    if dry_run {
        ensure!(retry.is_none(), "--dry-run cannot retry a blocked release");
        return super::self_update_preview();
    }
    run(retry)
}

fn run(retry: Option<&str>) -> Result<Ran> {
    let signers = option_env!("BOMBYX_RELEASE_SIGNERS")
        .filter(|value| !value.trim().is_empty())
        .context("this build has no enrolled release signers; install an official release using the verified download instructions")?;
    build_identity()?;
    let version = update::Version::parse(update::CURRENT)
        .context("this build has an invalid release version")?;
    let install = target_dir(version)?;
    let state_dir = install.join(".bombyx-update");
    fs::create_dir_all(&state_dir)
        .context("creating the update state directory")?;
    ensure!(
        fs::symlink_metadata(&state_dir)?.is_dir(),
        "update state directory must be a real directory"
    );
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(state_dir.join("lock"))?;
    lock.try_lock()
        .context("locking the installation for self-update")?;

    let work = TempDir::new_in(&state_dir)
        .context("creating update staging directory")?;
    let allowed = work.path().join("allowed-signers");
    fs::write(&allowed, format!("{}\n", signers.trim_end()))?;
    let mut backend = Installation {
        install,
        state_dir,
        work,
        allowed,
        remote: update::REPO_URL,
        transport: "https",
        refs: BTreeMap::new(),
        staged: None,
    };
    if let Some(tag) = retry {
        rustbase_updater::retry(&mut backend, tag)?;
    }
    let outcome = rustbase_updater::poll(&mut backend).with_context(|| {
        format!(
            "update failed; if the executable is missing, run {} self-update to recover",
            backend.install.join(RECOVERY).display()
        )
    })?;
    match outcome {
        Outcome::Activated { current, .. } => {
            println!("bombyx: updated to {}", current.tag());
        }
        Outcome::Recovered { current, blocked } => {
            println!("bombyx: restored {}", current.tag());
            for tag in blocked {
                eprintln!(
                    "bombyx: {tag} is blocked; use self-update --retry {tag} to retry it"
                );
            }
        }
        Outcome::Unchanged {
            current,
            not_admitted,
        } => {
            println!("bombyx: no eligible update for {}", current.tag());
            for candidate in not_admitted {
                eprintln!("bombyx: {} was not admitted", candidate.tag);
            }
        }
    }
    Ok(Ran::Ok)
}

struct Installation<'a> {
    install: PathBuf,
    state_dir: PathBuf,
    work: TempDir,
    allowed: PathBuf,
    remote: &'a str,
    transport: &'a str,
    refs: BTreeMap<String, String>,
    staged: Option<StagedRelease>,
}

struct StagedRelease {
    release: Release,
    tag_object: String,
    binary: PathBuf,
}

impl Installation<'_> {
    fn git(
        &self,
        args: impl IntoIterator<Item = impl AsRef<OsStr>>,
    ) -> Result<Output> {
        let git = bombyx::tool::resolve("git")
            .context("git is required for self-update")?;
        let mut command = Command::new(git);
        // Keep caller and checkout configuration out of the temporary verifier.
        command
            .current_dir(self.work.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                self.work.path().join("no-global-config"),
            )
            .env("GIT_ALLOW_PROTOCOL", self.transport);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_")
                && !matches!(
                    name.to_str(),
                    Some(
                        "GIT_CONFIG_NOSYSTEM"
                            | "GIT_CONFIG_GLOBAL"
                            | "GIT_ALLOW_PROTOCOL"
                    )
                )
            {
                command.env_remove(name);
            }
        }
        Ok(command.args(args).output()?)
    }

    fn git_text(&self, args: &[&str]) -> Result<String> {
        let output = self.git(args)?;
        ensure!(
            output.status.success(),
            "git {} failed: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr).trim(),
        );
        Ok(String::from_utf8(output.stdout)?)
    }

    fn verify_tag(&self, tag: &str) -> Result<Option<Release>> {
        ensure!(
            rustbase_updater::Version::parse(tag).is_some(),
            "expected a stable release tag"
        );
        let Some(expected) = self.refs.get(tag) else {
            return Ok(None);
        };
        if let Some(staged) = &self.staged
            && staged.release.tag() == tag
        {
            ensure!(
                *expected == staged.tag_object,
                "release tag {tag} moved during preparation"
            );
        }
        if !self.work.path().join("git").is_dir() {
            self.git_text(&["init", "--bare", "--template=", "git"])?;
        }
        let reference = format!("refs/tags/{tag}");
        self.git_text(&[
            "--git-dir=git",
            "fetch",
            "--no-tags",
            "--depth=1",
            self.remote,
            &reference,
        ])?;
        let actual = self.git_text(&[
            "--git-dir=git",
            "rev-parse",
            "--verify",
            "FETCH_HEAD",
        ])?;
        ensure!(
            actual.trim() == expected,
            "release tag {tag} changed during fetch"
        );
        if self
            .git_text(&["--git-dir=git", "cat-file", "-t", expected])?
            .trim()
            != "tag"
        {
            return Ok(None);
        }
        let object =
            self.git_text(&["--git-dir=git", "cat-file", "tag", expected])?;
        let Ok(release) = Release::from_tag(tag, &object) else {
            return Ok(None);
        };
        // Git verifies the last signature block it recognizes. Keep the
        // selected verifier tied to the SSH-only admission policy.
        let last_signature = object.lines().rev().find(|line| {
            line.starts_with("-----BEGIN SSH SIGNATURE-----")
                || line.starts_with("-----BEGIN PGP ")
                || line.starts_with("-----BEGIN SIGNED MESSAGE-----")
        });
        if last_signature != Some("-----BEGIN SSH SIGNATURE-----") {
            return Ok(None);
        }
        let mut allowed = OsString::from("gpg.ssh.allowedSignersFile=");
        allowed.push(&self.allowed);
        let verifier = bombyx::tool::resolve("ssh-keygen")
            .context("ssh-keygen is required to verify release tags")?;
        let mut program = OsString::from("gpg.ssh.program=");
        program.push(verifier);
        let signature = self.git([
            OsStr::new("--git-dir=git"),
            OsStr::new("-c"),
            &allowed,
            OsStr::new("-c"),
            &program,
            OsStr::new("verify-tag"),
            OsStr::new(expected),
        ])?;
        Ok(signature.status.success().then_some(release))
    }

    fn installed(&self) -> PathBuf {
        self.install.join(update::BINARY)
    }

    fn backup(&self) -> PathBuf {
        self.install.join(RECOVERY)
    }

    fn stage(&mut self, release: &Release) -> Result<()> {
        let installed = self.installed();
        let backup = self.backup();
        let temporary = NamedTempFile::new_in(&self.install)?.into_temp_path();
        fs::copy(&installed, &temporary)?;
        sync_binary(&temporary)?;
        temporary.persist(&backup)?;
        sync_directory(&self.install)?;

        let version =
            update::Version::parse(release.tag().trim_start_matches('v'))
                .context("invalid admitted release version")?;
        let triple = asset::target_triple()
            .context("no release archive for this platform")?;
        let plan = asset::plan(version, triple, self.work.path());
        let sums = fetch_verified(&plan, version)?;
        ensure!(ran_ok(&plan.extract)?, "could not extract {}", plan.archive);
        asset::confirm_unchanged(&plan.archive_path, &sums, &plan.archive)?;
        verify_binary(&plan.extracted, release)?;
        sync_binary(&plan.extracted)?;
        let tag_object = self
            .refs
            .get(release.tag())
            .context("admitted tag disappeared")?;
        self.staged = Some(StagedRelease {
            release: release.clone(),
            tag_object: tag_object.clone(),
            binary: plan.extracted,
        });
        Ok(())
    }

    fn switch(&self, release: &Release) -> Result<()> {
        if verify_binary(&self.installed(), release).is_ok() {
            return Ok(());
        }
        if let Some(staged) = &self.staged
            && staged.release == *release
        {
            update::place(&staged.binary, &self.install, &run_id())?;
        } else {
            let backup = self.backup();
            verify_binary(&backup, release)
                .context("checking the recovery copy")?;
            let copy = self.work.path().join("restore");
            fs::copy(backup, &copy)?;
            sync_binary(&copy)?;
            update::place(&copy, &self.install, &run_id())?;
        }
        sync_directory(&self.install)?;
        Ok(())
    }
}

impl Backend for Installation<'_> {
    fn load(&mut self) -> Result<State, String> {
        match fs::read(self.state_dir.join("state.json")) {
            Ok(bytes) => storage::decode::<Bombyx>(&bytes, &POLICY.to_owned())
                .map_err(detail),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Ok(State::default())
            }
            Err(error) => Err(detail(error)),
        }
    }

    fn save(&mut self, state: &State) -> Result<(), String> {
        let bytes = storage::encode::<Bombyx>(state, &POLICY.to_owned())
            .map_err(detail)?;
        let mut file =
            NamedTempFile::new_in(&self.state_dir).map_err(detail)?;
        file.write_all(&bytes).map_err(detail)?;
        file.as_file().sync_all().map_err(detail)?;
        file.persist(self.state_dir.join("state.json"))
            .map_err(detail)?;
        sync_directory(&self.state_dir).map_err(detail)
    }

    fn current(&mut self) -> Result<Release, String> {
        read_identity(&self.installed()).map_err(detail)
    }

    fn refresh(&mut self) -> Result<Vec<String>, String> {
        let refs = self
            .git_text(&["ls-remote", "--tags", "--refs", self.remote])
            .map_err(detail)?;
        self.refs = refs
            .lines()
            .filter_map(|line| {
                let (oid, reference) = line.split_once('\t')?;
                let tag = reference.strip_prefix("refs/tags/")?;
                rustbase_updater::Version::parse(tag)?;
                Some((tag.to_owned(), oid.to_owned()))
            })
            .collect();
        Ok(self.refs.keys().cloned().collect())
    }

    fn admit(&mut self, tag: &str) -> Result<Option<Release>, String> {
        self.verify_tag(tag).map_err(detail)
    }

    fn build(&mut self, release: &Release) -> Result<(), String> {
        self.stage(release).map_err(detail)
    }

    fn activate(&mut self, release: &Release) -> Result<(), String> {
        self.switch(release).map_err(detail)
    }

    fn healthy(&mut self, release: &Release) -> Result<(), String> {
        verify_binary(&self.installed(), release).map_err(detail)
    }
}

fn read_identity(binary: &Path) -> Result<Release> {
    let metadata = fs::symlink_metadata(binary)?;
    ensure!(
        metadata.is_file(),
        "expected a regular binary at {}",
        binary.display()
    );
    let output = Command::new(binary).arg("release-identity").output()?;
    ensure!(
        output.status.success(),
        "could not read release identity from {}",
        binary.display()
    );
    let text = std::str::from_utf8(&output.stdout)?.trim();
    let (tag, commit) = text
        .split_once(' ')
        .context("invalid release identity output")?;
    Release::new(tag, commit).map_err(|e| anyhow!(e))
}

fn verify_binary(binary: &Path, release: &Release) -> Result<()> {
    ensure!(
        read_identity(binary)? == *release,
        "{} does not identify as {} at {}",
        binary.display(),
        release.tag(),
        release.commit(),
    );
    Ok(())
}

fn detail(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn sync_binary(path: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.sync_all()
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    fs::File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests;

use std::process::Command;

use rustbase_updater::Transaction;

use super::*;

fn fixture<'a>(root: &Path, remote: &'a str) -> Installation<'a> {
    let install = root.join("install");
    let state_dir = install.join(".bombyx-update");
    fs::create_dir_all(&state_dir).unwrap();
    let work = TempDir::new_in(&state_dir).unwrap();
    let allowed = work.path().join("allowed-signers");
    Installation {
        install,
        state_dir,
        work,
        allowed,
        remote,
        transport: "file",
        refs: BTreeMap::new(),
        staged: None,
    }
}

fn checked(command: &mut Command) {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn admits_only_the_trusted_unchanged_ssh_tag() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("upstream");
    let key = root.path().join("test-signer");
    checked(
        Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(&key),
    );
    checked(Command::new("git").args(["init", "--template="]).arg(&repo));
    let git = || {
        let mut command = Command::new("git");
        command
            .current_dir(&repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", root.path().join("no-global-config"))
            .args([
                "-c",
                "user.name=Updater Test",
                "-c",
                "user.email=test@example.invalid",
            ]);
        command
    };
    checked(git().args(["commit", "--allow-empty", "-m", "Fixture"]));
    let sign = |message: &str| {
        let mut command = git();
        command
            .args(["-c", "gpg.format=ssh", "-c"])
            .arg(format!("user.signingkey={}", key.display()))
            .args(["tag", "-f", "-s", "v9.0.1", "-m", message]);
        checked(&mut command);
    };
    sign("First release");
    checked(git().args(["tag", "-a", "v9.0.2", "-m", "Unsigned release"]));

    let mut installation = fixture(root.path(), repo.to_str().unwrap());
    installation.refresh().unwrap();
    let public = fs::read_to_string(key.with_extension("pub")).unwrap();
    fs::write(
        &installation.allowed,
        format!("test namespaces=\"git\" {public}"),
    )
    .unwrap();
    let trusted = installation.verify_tag("v9.0.1").unwrap().unwrap();
    assert_eq!(trusted.tag(), "v9.0.1");
    assert!(installation.verify_tag("v9.0.2").unwrap().is_none());

    fs::write(&installation.allowed, "").unwrap();
    assert!(installation.verify_tag("v9.0.1").unwrap().is_none());
    sign("Moved release");
    assert!(
        installation
            .verify_tag("v9.0.1")
            .unwrap_err()
            .to_string()
            .contains("changed during fetch")
    );
    installation.staged = Some(StagedRelease {
        tag_object: installation.refs[trusted.tag()].clone(),
        release: trusted,
        binary: root.path().join("unused"),
    });
    installation.refresh().unwrap();
    assert!(
        installation
            .verify_tag("v9.0.1")
            .unwrap_err()
            .to_string()
            .contains("moved during preparation")
    );
}

#[test]
fn restores_the_previous_binary_before_accessing_the_remote() {
    let root = TempDir::new().unwrap();
    let mut installation = fixture(root.path(), "does-not-exist");
    let previous = Release::new("v9.0.1", &"1".repeat(40)).unwrap();
    let candidate = Release::new("v9.0.2", &"2".repeat(40)).unwrap();
    fixture_binary(root.path(), &previous, &installation.backup());

    let state = State {
        blocked: [candidate.tag().to_owned()].into_iter().collect(),
        pending: Some(Transaction {
            previous: previous.clone(),
            candidate: candidate.clone(),
        }),
    };
    installation.save(&state).unwrap();
    assert!(!installation.installed().exists());
    let outcome = rustbase_updater::poll(&mut installation).unwrap();
    assert!(
        matches!(outcome, Outcome::Recovered { current, .. } if current == previous)
    );
    assert_eq!(read_identity(&installation.installed()).unwrap(), previous);
    assert!(installation.load().unwrap().pending.is_none());
    assert!(installation.backup().is_file());
    assert!(!installation.work.path().join("git").exists());

    // Recover again after a newer candidate has already replaced the binary.
    let staged = installation.work.path().join(update::BINARY);
    fixture_binary(root.path(), &candidate, &staged);
    installation.staged = Some(StagedRelease {
        release: candidate.clone(),
        tag_object: "3".repeat(40),
        binary: staged,
    });
    installation.save(&state).unwrap();
    installation.activate(&candidate).unwrap();
    assert_eq!(read_identity(&installation.installed()).unwrap(), candidate);
    let outcome = rustbase_updater::poll(&mut installation).unwrap();
    assert!(
        matches!(outcome, Outcome::Recovered { current, .. } if current == previous)
    );
    assert_eq!(read_identity(&installation.installed()).unwrap(), previous);
}

fn fixture_binary(root: &Path, release: &Release, output: &Path) {
    let source = root.join("release.rs");
    fs::write(
        &source,
        format!(
            "fn main() {{ println!(\"{} {}\"); }}",
            release.tag(),
            release.commit()
        ),
    )
    .unwrap();
    checked(Command::new("rustc").arg(source).arg("-o").arg(output));
}

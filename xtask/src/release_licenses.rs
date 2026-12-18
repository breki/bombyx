use std::fs;
use std::path::Path;

use rustbase_xtask::{Config, licenses};

const UPDATER: &str = "rustbase-updater 0.1.0";
const UPDATER_ENTRY: &str =
    "name = \"rustbase-updater\"\nversion = \"0.1.0\"\n";
const UPDATER_REGISTRY: &str = concat!(
    "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
    "checksum = \"643b219c215121c645a063f7c9ef6781ad5ec5d01202e5ce06dce9fccca637d9\"\n",
);
const RULE: &str =
    "======================================================================";
// The published crate records this upstream source revision in
// .cargo_vcs_info.json and declares MIT, but its tarball omits LICENSE.
// Upstream: breki/rustbase@08bbf8809b990bb376741c1c52941b2cd6caa488:LICENSE
const UPDATER_LICENSE: &str =
    include_str!("../../docs/licenses/rustbase-updater-0.1.0.txt");

/// Write release attribution, supplying the one known missing notice.
pub fn write(
    cfg: &Config,
    output: &Path,
    target: Option<&str>,
) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let write_error = |e| format!("writing {}: {e}", output.display());
    fs::create_dir_all(parent).map_err(write_error)?;
    let staged =
        tempfile::NamedTempFile::new_in(parent).map_err(write_error)?;
    let options = licenses::Options {
        out: Some(staged.path()),
        package: Some("bombyx"),
        target,
        max_missing: 0,
    };
    if let Err(error) = licenses::write(cfg, &options) {
        if !error.contains("ship no licence text") || !error.contains(UPDATER) {
            return Err(error);
        }
        let lockfile = fs::read_to_string(cfg.root.join("Cargo.lock"))
            .map_err(|e| format!("reading Cargo.lock: {e}"))?;
        if !is_published_updater(&lockfile) {
            return Err("updater does not match the published crate".into());
        }
        licenses::write(
            cfg,
            &licenses::Options {
                max_missing: 1,
                ..options
            },
        )?;
        let report = fs::read_to_string(staged.path()).map_err(write_error)?;
        let complete = complete_report(&report)?;
        fs::write(staged.path(), complete).map_err(write_error)?;
    }
    staged.persist(output).map_err(|e| write_error(e.error))?;
    println!("Licenses OK -> {}", output.display());
    Ok(())
}

fn is_published_updater(lockfile: &str) -> bool {
    let mut matching = lockfile
        .split("[[package]]")
        .filter_map(|entry| entry.trim_start().strip_prefix(UPDATER_ENTRY));
    matching
        .next()
        .is_some_and(|entry| entry.starts_with(UPDATER_REGISTRY))
        && matching.next().is_none()
}

fn complete_report(report: &str) -> Result<String, String> {
    let (summary, _) = report
        .split_once(RULE)
        .ok_or("license report has no dependency sections")?;
    let missing = format!("  {UPDATER} -- MIT");
    if !summary.contains("ship no licence terms")
        || summary.trim_end().lines().last() != Some(missing.as_str())
    {
        return Err("unrecognized missing third-party license".into());
    }
    let heading = format!("{RULE}\n{UPDATER}\nSPDX: MIT\n{RULE}\n");
    let (before, after) = report
        .split_once(&heading)
        .ok_or("license report is missing the updater’s MIT section")?;
    Ok(format!(
        "{before}{heading}\n--- LICENSE (upstream source) ---\n{}\n{after}",
        UPDATER_LICENSE.trim_end()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_the_registry_artifact_with_the_exact_checksum() {
        let registry =
            format!("[[package]]\n{UPDATER_ENTRY}{UPDATER_REGISTRY}");
        let local = format!("[[package]]\n{UPDATER_ENTRY}");
        assert!(is_published_updater(&registry));
        assert!(!is_published_updater(
            &registry.replace("643b219c", "743b219c")
        ));
        assert!(!is_published_updater(&local));
        assert!(!is_published_updater(&format!("{registry}\n{local}")));
    }

    #[test]
    fn supplies_only_the_exact_updater_license() {
        let report = format!(
            "1 of them ship no licence terms.\n  {UPDATER} -- MIT\n\n{RULE}\n{UPDATER}\nSPDX: MIT\n{RULE}\n"
        );
        let output = complete_report(&report).unwrap();
        assert!(output.contains(UPDATER_LICENSE.trim_end()));
        assert!(
            complete_report(
                &report.replace("ship no licence terms", "unexpected wording")
            )
            .is_err()
        );
        assert!(
            complete_report(&report.replace(UPDATER, "another-crate 1.0.0"))
                .is_err()
        );
        assert!(
            complete_report(&report.replace(UPDATER, "rustbase-updater 0.1.1"))
                .is_err()
        );
    }
}

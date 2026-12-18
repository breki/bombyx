use std::cell::RefCell;
use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};

use rustbase_xtask::tee::Tee;

const WARNING_PERCENT: u32 = 90;

pub(super) struct Warnings {
    paths: Vec<PathBuf>,
    warned: RefCell<HashSet<String>>,
}

impl Warnings {
    pub(super) fn new(root: &Path) -> Self {
        let paths = [root.to_path_buf(), root.join("target"), env::temp_dir()]
            .into_iter()
            .chain(env::current_exe().ok())
            .chain(
                [
                    "CARGO_TARGET_DIR",
                    "CARGO_BUILD_TARGET_DIR",
                    "CARGO_BUILD_BUILD_DIR",
                    "CARGO_LLVM_COV_TARGET_DIR",
                ]
                .into_iter()
                .filter_map(env::var_os)
                .map(|path| root.join(path)),
            )
            .collect();
        Self {
            paths,
            warned: RefCell::default(),
        }
    }

    pub(super) fn report(&self, tee: &Tee) {
        // A build directory may not exist yet. Its nearest existing
        // ancestor is the filesystem Cargo would write to.
        let paths: HashSet<_> = self
            .paths
            .iter()
            .filter_map(|path| path.ancestors().find(|parent| parent.exists()))
            .collect();
        if paths.is_empty() {
            return;
        }
        let mut warned = self.warned.borrow_mut();
        for (volume, percent) in usage(&paths) {
            if should_warn(&mut warned, &volume, percent) {
                tee.eprintln(&format!(
                    "warning: filesystem {volume} is {percent}% full"
                ));
            }
        }
    }
}

fn should_warn(
    warned: &mut HashSet<String>,
    volume: &str,
    percent: u32,
) -> bool {
    percent >= WARNING_PERCENT && warned.insert(volume.to_owned())
}

#[cfg(unix)]
fn usage(paths: &HashSet<&Path>) -> Vec<(String, u32)> {
    let Ok(out) = std::process::Command::new("df")
        .env("LC_ALL", "C")
        .arg("-P")
        .args(paths)
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter_map(parse_df)
        .collect()
}

#[cfg(unix)]
fn parse_df(line: &str) -> Option<(String, u32)> {
    let fields: Vec<_> = line.split_whitespace().collect();
    fields
        .windows(5)
        .enumerate()
        .skip(1)
        .find_map(|(index, columns)| {
            columns[0].parse::<u64>().ok()?;
            columns[1].parse::<u64>().ok()?;
            columns[2].parse::<i64>().ok()?;
            let percent = columns[3].strip_suffix('%')?.parse().ok()?;
            Some((fields[index + 4..].join(" "), percent))
        })
}

#[cfg(windows)]
fn usage(paths: &HashSet<&Path>) -> Vec<(String, u32)> {
    let mut arguments = std::ffi::OsString::new();
    for path in paths {
        arguments.push(path);
        arguments.push("\n");
    }
    let Ok(out) = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(concat!(
            "$ErrorActionPreference = 'Stop'; ",
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8; ",
            "foreach ($path in $env:BOMBYX_VALIDATE_DISK_PATHS.Split([char]10)) { ",
            "if (!$path) { continue }; try { ",
            "$root = (Get-Item -LiteralPath $path -Force).PSDrive.Root; ",
            "$drive = [IO.DriveInfo]::new($root); ",
            "$total = $drive.TotalSize; if ($total -le 0) { continue }; ",
            "$used = $total - $drive.AvailableFreeSpace; ",
            "$percent = [Math]::Ceiling(100.0 * $used / $total); ",
            "[Console]::WriteLine(\"$percent`t$root\") ",
            "} catch { continue } }",
        ))
        .env("BOMBYX_VALIDATE_DISK_PATHS", arguments)
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (percent, volume) = line.split_once('\t')?;
            Some((volume.to_owned(), percent.parse().ok()?))
        })
        .collect()
}

#[cfg(not(any(unix, windows)))]
fn usage(_paths: &HashSet<&Path>) -> Vec<(String, u32)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_at_ninety_percent_once_per_filesystem() {
        let mut warned = HashSet::new();
        assert!(!should_warn(&mut warned, "/build", 89));
        assert!(should_warn(&mut warned, "/build", 90));
        assert!(!should_warn(&mut warned, "/build", 99));
        assert!(should_warn(&mut warned, "/temp", 95));
    }

    #[cfg(unix)]
    #[test]
    fn parses_portable_df_output_with_spaces_in_mount() {
        assert_eq!(
            parse_df("/dev/example 1000 900 100 90% /build volume"),
            Some(("/build volume".to_owned(), 90)),
        );
        assert_eq!(parse_df("unavailable"), None);
    }

    #[cfg(unix)]
    #[test]
    fn skips_percent_tokens_in_the_device_name() {
        assert_eq!(
            parse_df("lab 99% volume 1000 800 200 80% /build"),
            Some(("/build".to_owned(), 80)),
        );
        assert_eq!(
            parse_df("/dev/example 1000 1001 -1 101% /build"),
            Some(("/build".to_owned(), 101)),
        );
    }
}

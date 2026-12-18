//! `cargo xtask vault-skeleton` -- builds a new KeePassXC vault
//! holding one empty entry per secret a bombyx project needs, under
//! a random passphrase that must be changed on first use.
//!
//! The `/bombyx-onboard` command decides which secrets a project
//! needs and writes them to a spec file; this command does the
//! mechanical part. The passphrase is written to the terminal
//! device rather than to stdout, so it reaches the operator and
//! never a captured stream such as the assistant's transcript. The
//! command refuses to run without a terminal.
//!
//! `keepassxc-cli` cannot set the "change the master key" flag, so
//! the vault is built in three steps: create a draft under a
//! throwaway password, export it to XML and set the flag there,
//! then import that XML under the real passphrase. Every password
//! reaches `keepassxc-cli` on stdin, never as an argument.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The attachment name a generated deploy key is stored under.
pub const KEY_ATTACHMENT: &str = "id_ed25519";

/// The date written as the last master-key change. It is long
/// enough ago that [`CHANGE_DAYS`] has passed, so a change is due
/// when the vault is first opened.
const CHANGED_LONG_AGO: &str = "2000-01-01T00:00:00Z";

/// Days after a master-key change before the next one is due.
///
/// Twenty years rather than `0`: KeePass 2 counts the days since
/// the last change, and with `0` a change made today would be due
/// again on the next open, forever.
const CHANGE_DAYS: u32 = 7300;

/// Words in the generated passphrase. Seven words from the EFF
/// list give about 90 bits.
const PASSPHRASE_WORDS: &str = "7";

/// Decryption time for the draft, in milliseconds. The draft is
/// opened once per group and entry and then deleted, so it gets a
/// fast key derivation (100 ms, the lowest `keepassxc-cli`
/// accepts); the vault itself keeps the default.
const DRAFT_DECRYPT_MS: &str = "100";

/// The terminal device the passphrase is written to.
#[cfg(unix)]
const TERMINAL: &str = "/dev/tty";
/// The terminal device the passphrase is written to.
#[cfg(windows)]
const TERMINAL: &str = "CONOUT$";

/// A variable name bombyx accepts as a `vault.entries` key:
/// letters, digits and `_`, not starting with a digit.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VarName(String);

impl VarName {
    /// Checks `raw` and wraps it.
    ///
    /// # Errors
    ///
    /// Returns a message naming `raw` when it breaks the rule.
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.is_empty() {
            return Err("the variable name is empty".into());
        }
        if !raw.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!(
                "variable {raw:?} may hold only letters, digits and `_`"
            ));
        }
        if raw.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!("variable {raw:?} starts with a digit"));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The name, as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VarName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The path of an entry in the vault, such as `AWS/test/key`.
///
/// It passes bombyx's own `vault.entries` rule (no `"`, `\` or
/// control character) and also every rule `keepassxc-cli` needs to
/// read it as a path when it arrives as an argument: no empty, `.`
/// or `..` segment, no segment with space at either end, and no
/// segment starting with `-`, which would read as an option. A `|`
/// is refused because the spec uses it to start a note.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntryPath(String);

impl EntryPath {
    /// Checks `raw` and wraps it.
    ///
    /// # Errors
    ///
    /// Returns a message naming `raw` when it breaks a rule.
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.is_empty() {
            return Err("the entry path is empty".into());
        }
        if let Some(c) = raw
            .chars()
            .find(|&c| c.is_control() || matches!(c, '"' | '\\' | '|'))
        {
            return Err(format!("entry {raw:?} holds {c:?}"));
        }
        for seg in raw.split('/') {
            let why = if seg.is_empty() {
                "an empty segment"
            } else if seg == "." || seg == ".." {
                "a `.` or `..` segment"
            } else if seg.trim() != seg {
                "a segment with space at one end"
            } else if seg.starts_with('-') {
                "a segment starting with `-`"
            } else {
                continue;
            };
            return Err(format!("entry {raw:?} has {why}"));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The path, as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The groups above the entry, outermost first: `AWS` and
    /// `AWS/test` for `AWS/test/key`.
    fn parents(&self) -> Vec<&str> {
        self.0
            .match_indices('/')
            .map(|(i, _)| &self.0[..i])
            .collect()
    }
}

impl fmt::Display for EntryPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One line of the spec: a variable, the entry holding its value,
/// and an optional note stored on the entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Secret {
    /// The variable bombyx sets in the guest.
    pub var: VarName,
    /// The entry whose password is the value.
    pub path: EntryPath,
    /// What the secret is and where to get it.
    pub note: Option<String>,
}

/// Reads a spec: one `NAME = Group/Entry | note` per line, where
/// the note is optional and a blank line or a `#` line is skipped.
///
/// # Errors
///
/// Returns a message naming the line when a line is malformed, or
/// when two lines share a variable or an entry.
pub fn parse_spec(text: &str) -> Result<Vec<Secret>, String> {
    let mut secrets = Vec::new();
    let mut vars = HashSet::new();
    let mut paths = HashSet::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |e: String| format!("spec line {}: {e}", i + 1);
        let (var, rest) = line
            .split_once('=')
            .ok_or_else(|| at("expected `NAME = Group/Entry`".into()))?;
        let (path, note) = match rest.split_once('|') {
            Some((path, note)) => (path, Some(note.trim())),
            None => (rest, None),
        };
        let var = VarName::parse(var.trim()).map_err(at)?;
        let path = EntryPath::parse(path.trim()).map_err(at)?;
        if !vars.insert(var.clone()) {
            return Err(at(format!("variable `{var}` is listed twice")));
        }
        if !paths.insert(path.clone()) {
            return Err(at(format!("entry `{path}` is listed twice")));
        }
        let note = note.filter(|n| !n.is_empty()).map(str::to_owned);
        secrets.push(Secret { var, path, note });
    }
    Ok(secrets)
}

/// Every entry the vault will hold: the secrets and, when one is
/// named, the deploy key's entry.
///
/// # Errors
///
/// Returns a message when there is nothing to create, when the
/// deploy key's entry repeats a secret's, or when one entry's path
/// is also a group above another.
pub fn plan_entries<'a>(
    secrets: &'a [Secret],
    deploy_key: Option<&'a EntryPath>,
) -> Result<Vec<&'a EntryPath>, String> {
    let mut plan: Vec<&EntryPath> = secrets.iter().map(|s| &s.path).collect();
    if let Some(key) = deploy_key {
        if plan.contains(&key) {
            return Err(format!(
                "the deploy key's entry `{key}` is also a secret's entry"
            ));
        }
        plan.push(key);
    }
    if plan.is_empty() {
        return Err("nothing to create: the spec lists no secrets and \
                    no deploy key is named"
            .into());
    }
    let groups: HashSet<&str> = plan.iter().flat_map(|p| p.parents()).collect();
    if let Some(clash) = plan.iter().find(|p| groups.contains(p.as_str())) {
        return Err(format!(
            "`{clash}` is both an entry and a group above another entry"
        ));
    }
    Ok(plan)
}

/// The groups to create for `entries`, each once, every parent
/// before its children.
pub fn groups_for(entries: &[&EntryPath]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut groups = Vec::new();
    for group in entries.iter().flat_map(|e| e.parents()) {
        if seen.insert(group) {
            groups.push(group.to_owned());
        }
    }
    groups
}

/// Sets the vault's name and makes a master-key change due, in an
/// exported vault's XML.
///
/// # Errors
///
/// Returns a message naming the element when the XML lacks one of
/// the four this edits.
pub fn patch_meta(xml: &str, name: &str) -> Result<String, String> {
    let days = CHANGE_DAYS.to_string();
    let xml = set_element(xml, "DatabaseName", &escape_xml(name))?;
    let xml = set_element(&xml, "MasterKeyChanged", CHANGED_LONG_AGO)?;
    let xml = set_element(&xml, "MasterKeyChangeRec", &days)?;
    set_element(&xml, "MasterKeyChangeForce", &days)
}

/// Replaces the text of the first `tag` element in `xml` with
/// `value`, which must already be escaped. A self-closing element
/// is replaced by one holding `value`.
fn set_element(xml: &str, tag: &str, value: &str) -> Result<String, String> {
    let missing = || format!("the exported XML has no <{tag}> element");
    let open = format!("<{tag}>");
    let (start, end) = if let Some(start) = xml.find(&open) {
        let close = format!("</{tag}>");
        let body = start + open.len();
        let len = xml[body..].find(&close).ok_or_else(missing)?;
        (start, body + len + close.len())
    } else {
        let empty = format!("<{tag}/>");
        let start = xml.find(&empty).ok_or_else(missing)?;
        (start, start + empty.len())
    };
    Ok(format!(
        "{}<{tag}>{value}</{tag}>{}",
        &xml[..start],
        &xml[end..]
    ))
}

/// `text` with the five XML special characters escaped.
fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// The command-line arguments, gathered.
pub struct Request<'a> {
    /// The spec file listing the secrets.
    pub spec: &'a Path,
    /// Where the new vault goes; refused if something is there.
    pub database: &'a Path,
    /// The project's name, stored as the vault's name.
    pub name: &'a str,
    /// The entry that holds the deploy key, if any.
    pub deploy_key: Option<&'a str>,
    /// Whether to generate the key and attach it to that entry.
    pub generate_key: bool,
}

/// What a successful build hands back for printing.
struct Built {
    /// The vault's passphrase.
    passphrase: String,
    /// The generated deploy key's public half, if one was made.
    public_key: Option<String>,
}

/// Entry point for `cargo xtask vault-skeleton`.
///
/// # Errors
///
/// Returns a message when there is no terminal, the spec is
/// invalid, the vault already exists, or a `keepassxc-cli` or
/// `ssh-keygen` step fails. The half-built vault is removed in
/// that case.
pub fn vault_skeleton(req: &Request<'_>) -> Result<(), String> {
    let text = fs::read_to_string(req.spec)
        .map_err(|e| format!("cannot read {}: {e}", req.spec.display()))?;
    let secrets = parse_spec(&text)?;
    let key = req.deploy_key.map(EntryPath::parse).transpose()?;
    let plan = plan_entries(&secrets, key.as_ref())?;
    if req.name.trim().is_empty() {
        return Err("--name is empty".into());
    }
    let mut tty =
        fs::OpenOptions::new()
            .write(true)
            .open(TERMINAL)
            .map_err(|e| {
                format!(
                    "cannot open {TERMINAL} ({e}). Run this in your own \
                 terminal: the passphrase is written there and nowhere \
                 else"
                )
            })?;
    let database = std::path::absolute(req.database).map_err(|e| {
        format!("cannot resolve {}: {e}", req.database.display())
    })?;
    if fs::symlink_metadata(&database).is_ok() {
        return Err(format!(
            "{} already exists; vault-skeleton never overwrites a vault",
            database.display()
        ));
    }
    let built = build(req, &database, &secrets, key.as_ref(), &plan)
        .inspect_err(|_| {
            let _ = fs::remove_file(&database);
        })?;
    print_summary(&database, &secrets, key.as_ref(), req.generate_key);
    if let Some(public) = &built.public_key {
        println!(
            "\nAdd this public key to the repository as a deploy key \
             (read and write if the agent pushes):\n\n    {}",
            public.trim()
        );
    }
    writeln!(
        tty,
        "\nPassphrase, shown once and stored nowhere:\n\n    {}\n",
        built.passphrase
    )
    .map_err(|e| {
        // A vault whose passphrase nobody saw is useless, and the
        // next run would refuse to overwrite it.
        let _ = fs::remove_file(&database);
        format!("cannot write to {TERMINAL}, so the vault was removed: {e}")
    })?;
    println!(
        "\nChange it now. The vault asks for a change on first open, but \
         KeePassXC may not act on that:\n\n    keepassxc-cli db-edit -p {}",
        database.display()
    );
    Ok(())
}

/// Prints what the vault holds. Holds no secret, so it goes to
/// stdout.
fn print_summary(
    database: &Path,
    secrets: &[Secret],
    key: Option<&EntryPath>,
    generated: bool,
) {
    println!("Created {} with empty entries:\n", database.display());
    for s in secrets {
        println!("    {:<28} {}", s.var.as_str(), s.path);
    }
    if let Some(key) = key {
        let how = if generated {
            "a generated key"
        } else {
            "empty; attach the private key"
        };
        println!(
            "    {:<28} {key} (attachment `{KEY_ATTACHMENT}`: {how})",
            "deploy key"
        );
    }
}

/// Builds the vault at `database` and returns its passphrase.
fn build(
    req: &Request<'_>,
    database: &Path,
    secrets: &[Secret],
    key: Option<&EntryPath>,
    plan: &[&EntryPath],
) -> Result<Built, String> {
    let work = WorkDir::create(database)?;
    let draft = work.0.join("draft.kdbx");
    let throwaway = diceware()?;
    let mut create = vec![
        "db-create".as_ref(),
        "-t".as_ref(),
        DRAFT_DECRYPT_MS.as_ref(),
        "-p".as_ref(),
    ];
    create.push(draft.as_os_str());
    kp(&create, &twice(&throwaway))?;
    for group in groups_for(plan) {
        kp(
            &["mkdir".as_ref(), draft.as_os_str(), group.as_ref()],
            &throwaway,
        )?;
    }
    for s in secrets {
        let notes = match &s.note {
            Some(note) => format!("bombyx variable {}. {note}", s.var),
            None => format!("bombyx variable {}.", s.var),
        };
        add_entry(&draft, &throwaway, &s.path, &notes)?;
    }
    if let Some(key) = key {
        let notes = if req.generate_key {
            format!(
                "Repository deploy key for {}: the private key is the \
                 `{KEY_ATTACHMENT}` attachment.",
                req.name
            )
        } else {
            format!(
                "Repository deploy key for {}: attach the private key \
                 as `{KEY_ATTACHMENT}`.",
                req.name
            )
        };
        add_entry(&draft, &throwaway, key, &notes)?;
    }
    let xml = kp(&["export".as_ref(), draft.as_os_str()], &throwaway)?;
    let xml_path = work.0.join("skeleton.xml");
    fs::write(&xml_path, patch_meta(&xml, req.name)?)
        .map_err(|e| format!("cannot write {}: {e}", xml_path.display()))?;
    let passphrase = diceware()?;
    kp(
        &[
            "import".as_ref(),
            "-p".as_ref(),
            xml_path.as_os_str(),
            database.as_os_str(),
        ],
        &twice(&passphrase),
    )?;
    let public_key = match key {
        Some(key) if req.generate_key => Some(attach_new_key(
            &work.0,
            database,
            &passphrase,
            key,
            req.name,
        )?),
        _ => None,
    };
    check_entries(database, &passphrase, plan)?;
    Ok(Built {
        passphrase,
        public_key,
    })
}

/// Adds an entry with an empty password and `notes` to `db`.
fn add_entry(
    db: &Path,
    password: &str,
    path: &EntryPath,
    notes: &str,
) -> Result<(), String> {
    // `--notes=` keeps a note that starts with `-` from reading as
    // an option.
    let notes = format!("--notes={notes}");
    kp(
        &[
            "add".as_ref(),
            notes.as_ref(),
            db.as_os_str(),
            path.as_str().as_ref(),
        ],
        password,
    )
    .map(drop)
}

/// Generates an ed25519 key pair in `work`, attaches the private
/// half to `entry`, and returns the public half.
fn attach_new_key(
    work: &Path,
    database: &Path,
    passphrase: &str,
    entry: &EntryPath,
    name: &str,
) -> Result<String, String> {
    let private = work.join(KEY_ATTACHMENT);
    let comment = format!("{name} bombyx deploy key");
    let status = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", &comment, "-f"])
        .arg(&private)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("cannot run ssh-keygen: {e}"))?;
    if !status.success() {
        return Err(format!("ssh-keygen failed with {status}"));
    }
    kp(
        &[
            "attachment-import".as_ref(),
            database.as_os_str(),
            entry.as_str().as_ref(),
            KEY_ATTACHMENT.as_ref(),
            private.as_os_str(),
        ],
        passphrase,
    )?;
    let public = private.with_extension("pub");
    fs::read_to_string(&public)
        .map_err(|e| format!("cannot read {}: {e}", public.display()))
}

/// Confirms the finished vault opens with `passphrase` and holds
/// every planned entry.
fn check_entries(
    database: &Path,
    passphrase: &str,
    plan: &[&EntryPath],
) -> Result<(), String> {
    let listing = kp(
        &[
            "ls".as_ref(),
            "-R".as_ref(),
            "-f".as_ref(),
            database.as_os_str(),
        ],
        passphrase,
    )?;
    let present: HashSet<&str> = listing.lines().collect();
    match plan.iter().find(|p| !present.contains(p.as_str())) {
        Some(lost) => Err(format!("the finished vault lacks entry `{lost}`")),
        None => Ok(()),
    }
}

/// A fresh random passphrase from `keepassxc-cli diceware`.
fn diceware() -> Result<String, String> {
    let out = kp(
        &[
            "diceware".as_ref(),
            "-W".as_ref(),
            PASSPHRASE_WORDS.as_ref(),
        ],
        "",
    )?;
    let words = out.trim();
    if words.split(' ').count() < 2 {
        return Err("keepassxc-cli diceware returned no passphrase".into());
    }
    Ok(words.to_owned())
}

/// `password` as a new-password prompt wants it: entered, then
/// repeated.
fn twice(password: &str) -> String {
    format!("{password}\n{password}")
}

/// Runs `keepassxc-cli` with `args`, writes `input` and a newline
/// to its stdin, and returns its stdout.
///
/// `-q` is not passed: it also hides the error for a wrong
/// password. The prompts it would hide go to stderr, which is
/// shown only on failure, minus the prompt lines.
fn kp(args: &[&OsStr], input: &str) -> Result<String, String> {
    let what = args[0].to_string_lossy();
    let mut child = Command::new("keepassxc-cli")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run keepassxc-cli: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A command that reads nothing may exit before the write,
        // so a broken pipe here is not itself a failure.
        let _ = writeln!(stdin, "{input}");
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("keepassxc-cli {what}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let reason: Vec<&str> = stderr
            .lines()
            .filter(|l| !l.contains("password") || l.contains("rror"))
            .collect();
        return Err(format!(
            "keepassxc-cli {what} failed: {}",
            reason.join(" ").trim()
        ));
    }
    String::from_utf8(out.stdout)
        .map_err(|_| format!("keepassxc-cli {what} printed non-UTF-8"))
}

/// A temporary directory beside the vault for the draft, the XML
/// and a generated key, removed when dropped.
///
/// Beside the vault rather than in the system temp directory, so
/// the files stay on the disk and under the owner that the vault
/// itself uses.
struct WorkDir(PathBuf);

impl WorkDir {
    /// Creates `.<vault file name>.skeleton` beside `database`.
    /// Uses mode 0700 on Unix and default directory permissions elsewhere.
    fn create(database: &Path) -> Result<Self, String> {
        let file = database
            .file_name()
            .ok_or_else(|| format!("{} names no file", database.display()))?;
        let parent = database.parent().unwrap_or(Path::new("."));
        let mut name = std::ffi::OsString::from(".");
        name.push(file);
        name.push(".skeleton");
        let dir = parent.join(name);
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            let mut builder = builder;
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder
        };
        builder.create(&dir).map_err(|e| {
            format!(
                "cannot create {} ({e}); remove it if a run was \
                 interrupted",
                dir.display()
            )
        })?;
        Ok(Self(dir))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(raw: &str) -> EntryPath {
        EntryPath::parse(raw).expect(raw)
    }

    #[test]
    fn var_name_accepts_shell_names() {
        for ok in ["A", "_X", "ANTHROPIC_API_KEY", "a1_b2"] {
            assert!(VarName::parse(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn var_name_refuses_the_family() {
        for bad in ["", "1A", "A-B", "A B", "A.B", "É", "A=B"] {
            assert!(VarName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn entry_path_accepts_plain_and_nested_paths() {
        for ok in ["Git token", "AWS/test/maps-S3/access-key", "a'b/c"] {
            assert!(EntryPath::parse(ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn entry_path_refuses_the_family() {
        for bad in [
            "", "/A", "A/", "A//B", "/", ".", "..", "A/./B", "A/../B", " A",
            "A /B", "-A", "A/-B", "A\"B", "A\\B", "A\nB", "A\tB", "A|B",
        ] {
            assert!(EntryPath::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn parents_lists_each_group_outermost_first() {
        assert_eq!(path("AWS/test/key").parents(), ["AWS", "AWS/test"]);
        assert_eq!(path("key").parents(), Vec::<&str>::new());
    }

    #[test]
    fn parse_spec_reads_names_paths_and_notes() {
        let text = "# heading\n\n\
                    ANTHROPIC_API_KEY = Anthropic/API key | console\n\
                    GH_TOKEN=GitHub/token\n";
        let secrets = parse_spec(text).expect("valid");
        assert_eq!(secrets.len(), 2);
        assert_eq!(secrets[0].var.as_str(), "ANTHROPIC_API_KEY");
        assert_eq!(secrets[0].path.as_str(), "Anthropic/API key");
        assert_eq!(secrets[0].note.as_deref(), Some("console"));
        assert_eq!(secrets[1].path.as_str(), "GitHub/token");
        assert_eq!(secrets[1].note, None);
    }

    #[test]
    fn parse_spec_drops_an_empty_note() {
        let secrets = parse_spec("A = B |  \n").expect("valid");
        assert_eq!(secrets[0].note, None);
    }

    #[test]
    fn parse_spec_names_the_line_it_refuses() {
        for (text, line) in [
            ("A = B\nno equals sign\n", "line 2"),
            ("1A = B\n", "line 1"),
            ("A = \n", "line 1"),
            ("A = B\nC = B/\n", "line 2"),
        ] {
            let err = parse_spec(text).expect_err(text);
            assert!(err.contains(line), "{text:?}: {err}");
        }
    }

    #[test]
    fn parse_spec_refuses_a_repeated_variable_or_entry() {
        let err = parse_spec("A = X\nA = Y\n").expect_err("var");
        assert!(err.contains("`A`"), "{err}");
        let err = parse_spec("A = X\nB = X\n").expect_err("path");
        assert!(err.contains("`X`"), "{err}");
    }

    #[test]
    fn plan_entries_adds_the_deploy_key_last() {
        let secrets = parse_spec("A = G/a\n").expect("valid");
        let key = path("G/key");
        let plan = plan_entries(&secrets, Some(&key)).expect("valid");
        let names: Vec<_> = plan.iter().map(|p| p.as_str()).collect();
        assert_eq!(names, ["G/a", "G/key"]);
    }

    #[test]
    fn plan_entries_accepts_a_deploy_key_alone() {
        let key = path("key");
        assert_eq!(plan_entries(&[], Some(&key)).expect("valid").len(), 1);
    }

    #[test]
    fn plan_entries_refuses_an_empty_plan() {
        assert!(plan_entries(&[], None).is_err());
    }

    #[test]
    fn plan_entries_refuses_a_deploy_key_on_a_secrets_entry() {
        let secrets = parse_spec("A = G/a\n").expect("valid");
        let key = path("G/a");
        let err = plan_entries(&secrets, Some(&key)).expect_err("dup");
        assert!(err.contains("`G/a`"), "{err}");
    }

    #[test]
    fn plan_entries_refuses_an_entry_that_is_also_a_group() {
        let secrets = parse_spec("A = AWS\nB = AWS/key\n").expect("valid");
        let err = plan_entries(&secrets, None).expect_err("clash");
        assert!(err.contains("`AWS`"), "{err}");
        let key = path("AWS");
        let secrets = parse_spec("B = AWS/key\n").expect("valid");
        assert!(plan_entries(&secrets, Some(&key)).is_err());
    }

    #[test]
    fn groups_for_lists_each_group_once_parents_first() {
        let (a, b, c) = (path("AWS/test/a"), path("AWS/prod/b"), path("c"));
        let groups = groups_for(&[&a, &b, &c]);
        assert_eq!(groups, ["AWS", "AWS/test", "AWS/prod"]);
    }

    const META: &str = "<KeePassFile>\n\t<Meta>\n\
        \t\t<DatabaseName>Passwords</DatabaseName>\n\
        \t\t<MasterKeyChanged>2026-10-22T05:18:19Z</MasterKeyChanged>\n\
        \t\t<MasterKeyChangeRec>-1</MasterKeyChangeRec>\n\
        \t\t<MasterKeyChangeForce>-1</MasterKeyChangeForce>\n\
        \t</Meta>\n</KeePassFile>\n";

    #[test]
    fn patch_meta_makes_a_change_due_and_names_the_vault() {
        let xml = patch_meta(META, "my<proj>&co").expect("patched");
        assert!(
            xml.contains("<DatabaseName>my&lt;proj&gt;&amp;co</DatabaseName>")
        );
        assert!(xml.contains(
            "<MasterKeyChanged>2000-01-01T00:00:00Z</MasterKeyChanged>"
        ));
        assert!(xml.contains("<MasterKeyChangeRec>7300</MasterKeyChangeRec>"));
        assert!(
            xml.contains("<MasterKeyChangeForce>7300</MasterKeyChangeForce>")
        );
        assert!(
            xml.starts_with("<KeePassFile>")
                && xml.ends_with("</KeePassFile>\n")
        );
    }

    #[test]
    fn patch_meta_names_a_missing_element() {
        let xml = META.replace("MasterKeyChangeForce", "Other");
        let err = patch_meta(&xml, "p").expect_err("missing");
        assert!(err.contains("MasterKeyChangeForce"), "{err}");
    }

    #[test]
    fn patch_meta_handles_an_empty_name_element() {
        let xml = META.replace(
            "<DatabaseName>Passwords</DatabaseName>",
            "<DatabaseName/>",
        );
        let xml = patch_meta(&xml, "p").expect("patched");
        assert!(xml.contains("<DatabaseName>p</DatabaseName>"), "{xml}");
    }
}

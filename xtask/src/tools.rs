//! The tools the gate needs besides cargo, pinned in `gate/tools.toml`.
//!
//! cargo-nextest runs the tests, cargo-deny checks the dependencies and uv runs the Python
//! checks. Each check names the tools it needs ([`needed_by`]), and the `tools` check that opens
//! a gate run looks only at the tools of the checks that run, so the `test` job needs no uv and
//! the `python` job no nextest. CI installs exactly the pinned versions, and `cargo xtask tools`
//! reports any tool that is missing or at another version, so the same code cannot give different
//! verdicts. `cargo xtask tools --install` installs the cargo tools that are wrong and says how to
//! get uv; `--print-install-spec` prints the cargo pins in the form the setup action takes.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde::Deserialize;

use crate::ci::CiEvent;
use crate::process::{CargoCommand, capture_cargo, capture_found_program, run_cargo};
use crate::verdict::{Check, Finding, Verdict};
use crate::{Error, Result};

/// The file that pins the versions, relative to the repository root.
const TOOLS_FILE: &str = "gate/tools.toml";

/// Where to get uv, which `cargo install` cannot provide.
const UV_URL: &str = "https://docs.astral.sh/uv/";

/// A tool the gate knows how to check. Every one must be pinned, and no other may be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    /// Runs the tests.
    CargoNextest,
    /// Checks the dependencies.
    CargoDeny,
    /// Runs the Python checks (`ruff`, `pytest`), which `uv.lock` pins.
    Uv,
}

impl Tool {
    /// Every tool, in the order they are listed, checked and installed.
    pub const ALL: [Tool; 3] = [Tool::CargoNextest, Tool::CargoDeny, Tool::Uv];

    /// The name under `[tools]` in `gate/tools.toml`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CargoNextest => "cargo-nextest",
            Self::CargoDeny => "cargo-deny",
            Self::Uv => "uv",
        }
    }

    /// The tool called `name`, or `None` when the gate has no such tool.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Tool> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// True for the tools that `cargo install` and the setup action's install spec can provide.
    const fn is_cargo_tool(self) -> bool {
        matches!(self, Self::CargoNextest | Self::CargoDeny)
    }
}

/// The tools a check runs. There is no wildcard arm, so a new [`Check`] does not compile until
/// it is decided here.
///
/// `Test` runs nextest and `Deny` runs cargo-deny. The `python` check, which runs uv, is added
/// with the check itself.
#[must_use]
pub fn needed_by(check: Check) -> &'static [Tool] {
    match check {
        Check::Test => &[Tool::CargoNextest],
        Check::Deny => &[Tool::CargoDeny],
        Check::Tools
        | Check::Fmt
        | Check::Clippy
        | Check::Docs
        | Check::Lints
        | Check::AcTrace
        | Check::CommitMsg
        | Check::PrTitle
        | Check::PrBody
        | Check::Approval
        | Check::Github => &[],
    }
}

/// The tools that any of `checks` runs, in the order of [`Tool::ALL`].
#[must_use]
pub fn needed_by_all(checks: &[Check]) -> Vec<Tool> {
    Tool::ALL
        .into_iter()
        .filter(|tool| checks.iter().any(|check| needed_by(*check).contains(tool)))
        .collect()
}

/// A tool and the exact version the gate runs with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ToolPin {
    /// The name under `[tools]`; for the cargo tools it is also the crate, and for every tool the
    /// word its version output starts with, such as `cargo-deny` or `uv`.
    pub name: String,
    /// The version, such as `0.20.2`.
    pub version: String,
}

/// The table of `gate/tools.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolsFile {
    /// The tools the gate runs with.
    tools: BTreeMap<String, String>,
}

/// The names of the tools the gate checks, as the messages list them.
fn known_names() -> String {
    Tool::ALL.map(Tool::name).join(", ")
}

/// Parses the text of `gate/tools.toml`. A TOML error is reported by its line and nothing of the
/// text, because the parser's own message quotes the lines it complains about.
fn parse_tools_file(text: &str) -> Result<ToolsFile> {
    toml::from_str(text).map_err(|error| {
        let line = error.span().map(|span| {
            let before = text.get(..span.start).unwrap_or(text);
            before.matches('\n').count() + 1
        });
        let shape = format!(
            "it has the table `[tools]` that maps {} to versions, and nothing else",
            known_names()
        );
        config_error(match line {
            Some(line) => format!("not the expected TOML, near line {line}: {shape}"),
            None => format!("not the expected TOML: {shape}"),
        })
    })
}

/// The pins of `gate/tools.toml`, in the order of [`Tool::ALL`].
///
/// # Errors
///
/// Fails when the file cannot be read, is not the expected TOML, lacks one of the tools, pins
/// another tool, or has a version that is not one.
pub fn load_pins(root: &Path) -> Result<Vec<ToolPin>> {
    let path = root.join(TOOLS_FILE);
    let text = std::fs::read_to_string(&path).map_err(|source| Error::Io { path, source })?;
    parse_pins(&text)
}

/// The pins in `text`.
fn parse_pins(text: &str) -> Result<Vec<ToolPin>> {
    let file = parse_tools_file(text)?;
    if let Some(unknown) = file
        .tools
        .keys()
        .find(|name| Tool::from_name(name).is_none())
    {
        return Err(config_error(format!(
            "`{unknown}` is not a tool the gate checks; it checks {}",
            known_names()
        )));
    }
    Tool::ALL
        .iter()
        .map(|tool| {
            let name = tool.name();
            let version = file
                .tools
                .get(name)
                .ok_or_else(|| config_error(format!("no version for `{name}` under [tools]")))?;
            if !is_version(version) {
                return Err(config_error(format!(
                    "`{version}` is not a version of `{name}`"
                )));
            }
            Ok(ToolPin {
                name: name.to_owned(),
                version: version.clone(),
            })
        })
        .collect()
}

/// An error in `gate/tools.toml`.
fn config_error(message: String) -> Error {
    Error::Config {
        file: TOOLS_FILE.to_owned(),
        message,
    }
}

/// True for text that can be a version and cannot be read as an option: it starts with a digit
/// and has only letters, digits and `.`, `-`, `+`.
fn is_version(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// The version `tool` reports in its `--version` output: the second word of the line that starts
/// with the tool's name, such as `0.9.150` in `cargo-nextest 0.9.150 (a1b2c3d 2026-10-01)` or
/// `0.13.17` in `uv 0.13.17 (Homebrew 2026-12-16 aarch64-apple-darwin)`. `None` when no line has
/// that shape.
#[must_use]
pub fn parse_version(tool: &str, output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next()? != tool {
            return None;
        }
        words
            .next()
            .filter(|version| is_version(version))
            .map(str::to_owned)
    })
}

/// The pins of the cargo tools as the setup action takes them: `name@version`, joined with
/// commas. uv is not in it: the action cannot install it.
#[must_use]
pub fn install_spec(pins: &[ToolPin]) -> String {
    pins.iter()
        .filter(|pin| Tool::from_name(&pin.name).is_some_and(Tool::is_cargo_tool))
        .map(|pin| format!("{}@{}", pin.name, pin.version))
        .collect::<Vec<_>>()
        .join(",")
}

/// [`install_spec`] for the cargo tools that the checks `checks` run, and no other.
#[must_use]
pub fn install_spec_for(pins: &[ToolPin], checks: &[Check]) -> String {
    let needed: Vec<&str> = needed_by_all(checks).into_iter().map(Tool::name).collect();
    let wanted: Vec<ToolPin> = pins
        .iter()
        .filter(|pin| needed.contains(&pin.name.as_str()))
        .cloned()
        .collect();
    install_spec(&wanted)
}

/// The pinned version of the tool called `name`.
///
/// # Errors
///
/// Fails when `name` is not a tool the gate pins.
pub fn pin_version<'a>(pins: &'a [ToolPin], name: &str) -> Result<&'a str> {
    pins.iter()
        .find(|pin| pin.name == name)
        .map(|pin| pin.version.as_str())
        .ok_or_else(|| config_error(format!("`{name}` is not a tool the gate pins")))
}

/// `cargo install --locked <tool> --version <version>`, as a command to run.
fn install_command(pin: &ToolPin) -> CargoCommand {
    CargoCommand {
        args: ["install", "--locked", &pin.name, "--version", &pin.version]
            .map(str::to_owned)
            .to_vec(),
        env: Vec::new(),
        env_remove: Vec::new(),
    }
}

/// How to get the pinned tool, as a person reads it in a finding: the install command for a cargo
/// tool, and where to get uv.
fn install_text(pin: &ToolPin) -> String {
    match Tool::from_name(&pin.name) {
        Some(Tool::Uv) => format!("get uv {} from {UV_URL}", pin.version),
        _ => format!("run `cargo {}`", install_command(pin).args.join(" ")),
    }
}

/// What asking a tool for its version gave.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Installed {
    /// The tool is not installed, or failed.
    Missing,
    /// The tool answered with something that has no version in it.
    Unreadable(String),
    /// The version the tool reported.
    Version(String),
}

/// Asks the tool of `pin` for its version: cargo tools through cargo, uv as a program of its own.
fn probe(root: &Path, pin: &ToolPin) -> Result<Installed> {
    let output = match Tool::from_name(&pin.name) {
        None => return Ok(Installed::Missing),
        Some(Tool::Uv) => capture_found_program(root, pin.name.as_str(), &["--version"])?,
        Some(_) => {
            let subcommand = pin.name.strip_prefix("cargo-").unwrap_or(&pin.name);
            let cmd = CargoCommand {
                args: vec![subcommand.to_owned(), "--version".to_owned()],
                env: Vec::new(),
                env_remove: Vec::new(),
            };
            capture_cargo(root, &cmd)?
        }
    };
    Ok(match output {
        None => Installed::Missing,
        Some(output) => match parse_version(&pin.name, &output) {
            Some(version) => Installed::Version(version),
            None => Installed::Unreadable(output.trim().to_owned()),
        },
    })
}

/// A finding when the installed tool is not the pinned one, saying how to get the pinned one.
fn judge(pin: &ToolPin, installed: &Installed) -> Option<Finding> {
    let ToolPin { name, version } = pin;
    let fix = install_text(pin);
    let message = match installed {
        Installed::Version(found) if found == version => return None,
        Installed::Version(found) => {
            format!("{name} {found} is installed but {TOOLS_FILE} pins {version}; {fix}")
        }
        Installed::Missing => {
            format!("{name} is not installed; {TOOLS_FILE} pins {version}; {fix}")
        }
        Installed::Unreadable(output) => format!(
            "cannot read the version of {name} from its output ({output:?}); {TOOLS_FILE} pins \
             {version}; {fix}"
        ),
    };
    Some(Finding::new(message))
}

/// Asks the pinned `tools` for their versions with `probe` and reports each one that is missing
/// or differs.
fn check_installed_with(
    root: &Path,
    tools: &[Tool],
    probe: impl Fn(&Path, &ToolPin) -> Result<Installed>,
) -> Result<Verdict> {
    let mut findings = Vec::new();
    for pin in load_pins(root)? {
        if Tool::from_name(&pin.name).is_some_and(|tool| tools.contains(&tool)) {
            findings.extend(judge(&pin, &probe(root, &pin)?));
        }
    }
    Ok(Verdict::with(Check::Tools, findings))
}

/// Asks for the version of each of `tools` and reports each one that is missing or differs.
///
/// # Errors
///
/// Fails when the pins cannot be loaded or a program cannot be started.
pub fn check_installed(root: &Path, tools: &[Tool]) -> Result<Verdict> {
    check_installed_with(root, tools, probe)
}

/// [`run_for`] with the probe given, so a test can say which tools are installed.
fn run_for_with(
    root: &Path,
    checks: &[Check],
    probe: impl Fn(&Path, &ToolPin) -> Result<Installed>,
    _out: &mut dyn Write,
) -> Result<Verdict> {
    let needed = needed_by_all(checks);
    let mut verdict = check_installed_with(root, &needed, probe)?;
    if needed.is_empty() {
        verdict
            .notes
            .push("no check of this run needs a pinned tool".to_owned());
    }
    Ok(verdict)
}

/// The `tools` check of a gate run: asks for the version of every tool the checks `checks` need,
/// and of no other, because a tool that no check of the run uses cannot change a verdict. Passes
/// with a note when no check needs a tool.
///
/// # Errors
///
/// Fails when the pins cannot be loaded or a program cannot be started.
pub fn run_for(root: &Path, checks: &[Check], out: &mut dyn Write) -> Result<Verdict> {
    run_for_with(root, checks, probe, out)
}

/// Runs `cargo install --locked <tool> --version <v>` for every pinned cargo tool that is missing
/// or at another version. Cargo shows its own output; installing compiles the tool, which takes
/// minutes and needs the network. uv is not installed: when it is wrong, how to get it is written
/// to `out`.
///
/// # Errors
///
/// Fails when the pins cannot be loaded, a program cannot be started, an install fails, or `out`
/// cannot be written.
pub fn install_missing(root: &Path, out: &mut dyn Write) -> Result<()> {
    for pin in load_pins(root)? {
        if matches!(probe(root, &pin)?, Installed::Version(found) if found == pin.version) {
            continue;
        }
        if !Tool::from_name(&pin.name).is_some_and(Tool::is_cargo_tool) {
            writeln!(out, "{} {}: {}", pin.name, pin.version, install_text(&pin))
                .map_err(crate::report::output_error)?;
            continue;
        }
        let cmd = install_command(&pin);
        if !run_cargo(root, &cmd)? {
            return Err(Error::Command {
                program: "cargo".to_owned(),
                args: cmd.args,
                status: None,
                stderr: "the install failed; cargo's output is above".to_owned(),
            });
        }
    }
    Ok(())
}

/// The `tools` check of the standalone subcommand, with every pin: [`check_installed`] for all of
/// [`Tool::ALL`], with the same arguments as every other check's `run`. `_ci` and `_out` are not
/// used.
///
/// # Errors
///
/// As [`check_installed`].
pub fn run(root: &Path, _ci: Option<&CiEvent>, _out: &mut dyn Write) -> Result<Verdict> {
    check_installed(root, &Tool::ALL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn pin(name: &str, version: &str) -> ToolPin {
        ToolPin {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    fn pins() -> Vec<ToolPin> {
        vec![
            pin("cargo-nextest", "0.9.150"),
            pin("cargo-deny", "0.20.2"),
            pin("uv", "0.13.17"),
        ]
    }

    /// A probe that finds no tool at all.
    fn nothing_installed() -> impl Fn(&Path, &ToolPin) -> crate::Result<Installed> {
        |_root, _pin| Ok(Installed::Missing)
    }

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn io_error(path: PathBuf) -> impl FnOnce(std::io::Error) -> crate::Error {
        move |source| crate::Error::Io { path, source }
    }

    #[test]
    fn parses_tool_versions() {
        assert_eq!(
            parse_version(
                "cargo-nextest",
                "cargo-nextest 0.9.150 (a1b2c3d4e 2026-10-01)\n"
            ),
            Some("0.9.150".to_owned())
        );
        assert_eq!(
            parse_version("cargo-deny", "cargo-deny 0.20.2\n"),
            Some("0.20.2".to_owned())
        );
        assert_eq!(parse_version("cargo-deny", "garbage"), None);
        assert_eq!(parse_version("cargo-deny", ""), None);
        assert_eq!(parse_version("cargo-deny", "cargo-deny"), None);
        assert_eq!(parse_version("cargo-deny", "cargo-deny nightly"), None);
        assert_eq!(parse_version("cargo-deny", "cargo-nextest 0.9.150"), None);
        assert_eq!(
            parse_version(
                "uv",
                "uv 0.13.17 (Homebrew 2026-12-16 aarch64-apple-darwin)\n"
            ),
            Some("0.13.17".to_owned())
        );
    }

    #[test]
    fn install_spec_lists_pins_in_order() {
        // uv is not a cargo tool, so the setup action cannot install it.
        assert_eq!(
            install_spec(&pins()),
            "cargo-nextest@0.9.150,cargo-deny@0.20.2"
        );
        assert_eq!(install_spec(&[]), "");
    }

    #[test]
    fn pins_load_from_gate_tools_toml() -> crate::Result<()> {
        assert_eq!(load_pins(&repo_root())?, pins());
        Ok(())
    }

    #[test]
    fn pins_come_out_in_the_fixed_order_whatever_the_file_order() -> crate::Result<()> {
        let text =
            "[tools]\nuv = \"0.13.17\"\ncargo-deny = \"0.20.2\"\ncargo-nextest = \"0.9.150\"\n";
        assert_eq!(parse_pins(text)?, pins());
        Ok(())
    }

    #[test]
    fn a_tools_file_with_a_missing_unknown_or_malformed_pin_is_a_config_error() {
        let complete = "cargo-nextest = \"0.9.150\"\ncargo-deny = \"0.20.2\"\nuv = \"0.13.17\"\n";
        let cases = [
            (
                "[tools]\ncargo-nextest = \"0.9.150\"\nuv = \"0.13.17\"\n".to_owned(),
                "cargo-deny",
            ),
            (
                "[tools]\ncargo-nextest = \"0.9.150\"\ncargo-deny = \"0.20.2\"\n".to_owned(),
                "no version for `uv`",
            ),
            (
                format!("[tools]\n{complete}cargo-fuzz = \"0.12.0\"\n"),
                "cargo-fuzz",
            ),
            (
                format!("[tools]\n{complete}\n[other]\nx = 1\n"),
                "near line 6",
            ),
            (
                "[tools]\ncargo-nextest = \"--git\"\ncargo-deny = \"0.20.2\"\nuv = \"0.13.17\"\n"
                    .to_owned(),
                "--git",
            ),
            ("[tools\n".to_owned(), "tools"),
        ];
        for (text, mentions) in cases {
            let result = parse_pins(&text);
            assert!(
                matches!(&result, Err(crate::Error::Config { file, message })
                    if file == "gate/tools.toml" && message.contains(mentions)),
                "{text:?}: {result:?}"
            );
        }
    }

    #[test]
    fn a_tools_file_that_is_not_the_expected_toml_is_reported_by_line_only() {
        // The error of the TOML parser quotes the lines it complains about, so the message is
        // built from the line number alone, as it is for the other files of `gate/`.
        let cases = [
            ("[tools\nSECRET = \"x\"\n", 1),
            (
                "[tools]\ncargo-nextest = \"0.9.150\"\n\n[SECRET]\nx = 1\n",
                4,
            ),
            ("tools = \"SECRET\"\n", 1),
            ("[tools]\ncargo-nextest = [\"SECRET\"]\n", 2),
            ("# SECRET\n[tools]\nSECRET = 5\n", 3),
        ];
        for (text, line) in cases {
            let result = parse_pins(text);
            let Err(crate::Error::Config { file, message }) = &result else {
                panic!("{text:?}: {result:?}");
            };
            assert_eq!(file, "gate/tools.toml");
            assert!(
                message.starts_with(&format!("not the expected TOML, near line {line}")),
                "{text:?}: {message}"
            );
            assert!(!message.contains("SECRET"), "{message}");
            assert!(!message.contains('\n'), "{message:?}");
        }
    }

    #[test]
    fn a_missing_tools_file_is_an_io_error() {
        let root = std::env::temp_dir().join("xtask-no-such-repo");
        let result = load_pins(&root);
        assert!(
            matches!(&result, Err(crate::Error::Io { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn the_install_command_is_cargo_install_locked_with_the_pinned_version() {
        let command = install_command(&pin("cargo-deny", "0.20.2"));
        let expected = CargoCommand {
            args: ["install", "--locked", "cargo-deny", "--version", "0.20.2"]
                .map(str::to_owned)
                .to_vec(),
            env: Vec::new(),
            env_remove: Vec::new(),
        };
        assert_eq!(command, expected);
        assert_eq!(
            install_text(&pin("cargo-deny", "0.20.2")),
            "run `cargo install --locked cargo-deny --version 0.20.2`"
        );
    }

    #[test]
    fn the_installed_version_must_equal_the_pin() {
        let deny = pin("cargo-deny", "0.20.2");
        assert_eq!(judge(&deny, &Installed::Version("0.20.2".to_owned())), None);
    }

    #[test]
    fn every_other_state_is_a_finding_with_the_install_command() {
        let deny = pin("cargo-deny", "0.20.2");
        let states = [
            (Installed::Version("0.20.1".to_owned()), "0.20.1"),
            (Installed::Missing, "not installed"),
            (Installed::Unreadable("oops".to_owned()), "oops"),
        ];
        for (state, mentions) in states {
            let message = judge(&deny, &state)
                .map(|finding| finding.message)
                .unwrap_or_default();
            assert!(message.contains(mentions), "{message}");
            assert!(
                message.contains("cargo install --locked cargo-deny --version 0.20.2"),
                "{message}"
            );
        }
    }

    fn repo_with_impossible_pins() -> crate::Result<tempfile::TempDir> {
        // No tool is ever released as 0.0.1, so a probe that finds any tool at all mismatches.
        let root = tempfile::tempdir().map_err(io_error(PathBuf::from("<temp>")))?;
        let gate = root.path().join("gate");
        std::fs::create_dir(&gate).map_err(io_error(gate.clone()))?;
        let file = gate.join("tools.toml");
        std::fs::write(
            &file,
            "[tools]\ncargo-nextest = \"0.0.1\"\ncargo-deny = \"0.0.1\"\nuv = \"0.0.1\"\n",
        )
        .map_err(io_error(file))?;
        Ok(root)
    }

    fn mentioned(verdict: &Verdict) -> Vec<&'static str> {
        Tool::ALL
            .into_iter()
            .filter(|tool| {
                verdict
                    .findings
                    .iter()
                    .any(|finding| finding.message.starts_with(tool.name()))
            })
            .map(Tool::name)
            .collect()
    }

    #[test]
    fn a_tool_that_is_not_at_its_pin_fails_the_check() -> crate::Result<()> {
        let root = repo_with_impossible_pins()?;
        let verdict = check_installed(root.path(), &Tool::ALL[..2])?;
        assert_eq!(verdict.check, Check::Tools);
        assert_eq!(verdict.findings.len(), 2);
        for (finding, tool) in verdict.findings.iter().zip(["cargo-nextest", "cargo-deny"]) {
            let expected = format!("cargo install --locked {tool} --version 0.0.1");
            assert!(finding.message.contains(&expected), "{}", finding.message);
        }
        Ok(())
    }

    #[test]
    fn every_check_names_the_tools_it_needs() {
        assert_eq!(needed_by(Check::Test), [Tool::CargoNextest]);
        assert_eq!(needed_by(Check::Deny), [Tool::CargoDeny]);
        for check in [
            Check::Fmt,
            Check::Clippy,
            Check::Docs,
            Check::Lints,
            Check::AcTrace,
        ] {
            assert_eq!(needed_by(check), [], "{check:?}");
        }
    }

    // AC: MP-00.3
    #[test]
    fn only_the_tools_of_the_selected_checks_are_needed() {
        assert_eq!(needed_by_all(&[Check::Tools, Check::Fmt]), []);
        assert_eq!(
            needed_by_all(&[Check::Deny, Check::Test]),
            [Tool::CargoNextest, Tool::CargoDeny]
        );
    }

    // AC: MP-00.3
    #[test]
    fn a_run_without_tool_checks_passes_with_no_tool_installed() -> crate::Result<()> {
        let root = repo_with_impossible_pins()?;
        let mut out = Vec::new();
        let verdict = run_for_with(
            root.path(),
            &[Check::Tools, Check::Fmt],
            nothing_installed(),
            &mut out,
        )?;
        assert!(verdict.passed(), "{verdict:?}");
        assert!(
            !verdict.notes.is_empty(),
            "a run that checks nothing says so"
        );
        Ok(())
    }

    // AC: MP-00.3
    #[test]
    fn only_the_tools_of_the_selected_checks_are_asked_for() -> crate::Result<()> {
        let root = repo_with_impossible_pins()?;
        let mut out = Vec::new();
        let mut run =
            |checks: &[Check]| run_for_with(root.path(), checks, nothing_installed(), &mut out);
        assert_eq!(mentioned(&run(&[Check::Test])?), ["cargo-nextest"]);
        assert_eq!(
            mentioned(&run(&[Check::Deny, Check::Lints])?),
            ["cargo-deny"]
        );
        // Without a list of checks, every pin is checked.
        let all = check_installed_with(root.path(), &Tool::ALL, nothing_installed())?;
        assert_eq!(mentioned(&all), Tool::ALL.map(Tool::name));
        Ok(())
    }

    #[test]
    fn a_missing_uv_names_the_pin_and_where_to_get_it() {
        let uv = pin("uv", "0.13.17");
        let message = judge(&uv, &Installed::Missing)
            .map(|finding| finding.message)
            .unwrap_or_default();
        assert!(message.starts_with("uv is not installed"), "{message}");
        assert!(message.contains("0.13.17"), "{message}");
        assert!(message.contains("https://docs.astral.sh/uv/"), "{message}");
        assert!(!message.contains("cargo install"), "{message}");
    }

    #[test]
    fn uv_is_not_a_cargo_tool() {
        assert_eq!(Tool::from_name("uv"), Some(Tool::Uv));
        assert_eq!(Tool::from_name("ruff"), None);
        let cargo: Vec<Tool> = Tool::ALL
            .into_iter()
            .filter(|t| t.is_cargo_tool())
            .collect();
        assert_eq!(cargo, [Tool::CargoNextest, Tool::CargoDeny]);
    }

    #[test]
    fn the_install_spec_of_selected_checks_lists_their_cargo_tools_only() {
        assert_eq!(install_spec_for(&pins(), &[Check::Fmt]), "");
        assert_eq!(
            install_spec_for(&pins(), &[Check::Test]),
            "cargo-nextest@0.9.150"
        );
        assert_eq!(
            install_spec_for(&pins(), &[Check::Deny, Check::Test]),
            "cargo-nextest@0.9.150,cargo-deny@0.20.2"
        );
    }

    #[test]
    fn the_pin_of_one_tool_is_looked_up_by_name() -> crate::Result<()> {
        let pins = pins();
        assert_eq!(pin_version(&pins, "uv")?, "0.13.17");
        let result = pin_version(&pins, "ruff");
        assert!(
            matches!(&result, Err(crate::Error::Config { .. })),
            "{result:?}"
        );
        Ok(())
    }
}

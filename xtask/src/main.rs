//! The `cargo xtask` command line: gate tooling (`docs/gate.md`).
//!
//! Every check is a subcommand named like the check. Exit code 0 means the check passed, 1 that
//! it found something, and 2 that it could not run.
//!
//! Adding a check is one arm in `run`: call the check's `run(root, ci, out)`, which gathers its
//! own inputs and returns a verdict, and let `report::emit` write it. Also add it to
//! `gate::run_check`, which the compiler asks for. `gate` is the one subcommand with many
//! verdicts: `gate::run` (like `gate::run_pr` for `pr`) writes its own table, so its arm does not
//! go through `report::emit`; under GitHub Actions it hands all verdicts to `report::publish`
//! (annotations and the step summary) instead.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;
use xtask::branch::Phase;
use xtask::checks::{
    ac_trace, approval,
    cargo_cmds::{self, Packages},
    commit_msg, data_licences, lints, pr_body, pr_title, python, results,
};
use xtask::gate;
use xtask::git::Git;
use xtask::github::gh_cli::GhCli;
use xtask::github::settings::{self, Desired};
use xtask::verdict::{Check, Verdict};
use xtask::view::Shared;
use xtask::{Error, ci, needs, report, tools, watch};

/// Gate tooling for this workspace (`docs/gate.md`).
#[derive(Parser)]
#[command(name = "xtask")]
struct Cli {
    /// The repository root. Defaults to the workspace this xtask was built from.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check that the installed tools have the versions pinned in `gate/tools.toml`.
    Tools {
        /// Install the pinned cargo tools that are missing or at another version (takes minutes
        /// and needs the network), and say how to get uv; then check.
        #[arg(long, conflicts_with_all = ["print_install_spec", "print_pin"])]
        install: bool,
        /// Print the pins of the cargo tools as `name@version,…`, the form the setup action
        /// takes, and nothing else.
        #[arg(long, conflicts_with = "print_pin")]
        print_install_spec: bool,
        /// With `--print-install-spec`: only the tools these checks need (comma-separated), as a
        /// gate run of them would check.
        #[arg(
            long = "for",
            value_delimiter = ',',
            requires = "print_install_spec",
            value_parser = gate::parse_selectable
        )]
        checks: Vec<Check>,
        /// Print the pinned version of one tool, such as `uv`, and nothing else.
        #[arg(long, value_name = "TOOL")]
        print_pin: Option<String>,
    },
    /// Check the formatting of every crate.
    Fmt,
    /// Run clippy on every crate with warnings denied.
    Clippy,
    /// Run the tests and the doc tests of every crate.
    Test,
    /// Build the documentation of every crate with warnings denied.
    Docs,
    /// Check licences, advisories, bans and sources.
    Deny,
    /// Check the lint list, the tool configuration and the attributes in the sources.
    Lints,
    /// Check that every acceptance criterion of the phase has a tagged test, and that every tag
    /// names a criterion.
    ///
    /// The phase is the one of the branch: the head branch of the pull request under GitHub
    /// Actions, else the branch that is checked out. Only `phase/PNN-…` has a phase; elsewhere
    /// only the rules for tags are checked.
    AcTrace {
        /// The phase to check, instead of the phase of the branch.
        #[arg(long, value_name = "PNN")]
        phase: Option<Phase>,
    },
    /// Check the Python project: `ruff format --check`, `ruff check` and `pytest` through uv, a
    /// reason on every suppression, `skip` and `xfail`, and no ruff configuration outside the root
    /// `pyproject.toml`.
    Python,
    /// Check `data/`: no motion data is tracked by git, and every file in `data/` has an entry in
    /// `data/LICENSES.md` with its SHA-256.
    DataLicences,
    /// Check `docs/results/`: every `*.json` in it, at any depth, is a valid results file
    /// (`docs/contracts/results.md`), and nothing else is there but `.gitkeep` and `answer.md`.
    #[command(visible_alias = "results-check")]
    Results,
    /// Say whether a run needs any of the checks: `true` or `false`.
    ///
    /// Decides as `gate` does (`docs/gate.md` §1, pull requests that change no code), so CI can
    /// skip installing what a check needs when the check is not needed. Under GitHub
    /// Actions the answer is also appended to the step outputs as `needed=true` or `needed=false`.
    Needs {
        /// The checks to ask about, comma separated.
        #[arg(required = true, value_delimiter = ',', value_parser = gate::parse_selectable)]
        checks: Vec<Check>,
    },
    /// Check that every commit of the branch is a Conventional Commit.
    ///
    /// Under GitHub Actions the commits and the branch come from the event. Any flag here
    /// replaces the event and takes the rest from git instead.
    CommitMsg {
        /// The commit before the first one to check. Default: the merge base of the head and
        /// `origin/main`.
        #[arg(long, value_name = "REV")]
        base: Option<String>,
        /// The last commit to check. Default: `HEAD`.
        #[arg(long, value_name = "REV")]
        head: Option<String>,
        /// The branch the commits are on, which decides whether `Phase:` is needed. Default:
        /// the branch that is checked out.
        #[arg(long, value_name = "NAME")]
        branch: Option<String>,
    },
    /// Check that the pull request title is a Conventional Commit that matches the branch.
    ///
    /// Under GitHub Actions the title and the branch come from the pull request event. A title
    /// only exists on a pull request, so anywhere else `--title` is needed; it replaces the event.
    PrTitle {
        /// The title to check.
        #[arg(long, value_name = "TEXT")]
        title: Option<String>,
        /// The branch the pull request is from, which decides how the title must end. Default:
        /// the branch that is checked out.
        #[arg(long, value_name = "NAME", requires = "title")]
        branch: Option<String>,
    },
    /// Check that the pull request description has every section of the template, filled.
    ///
    /// Under GitHub Actions the description comes from the pull request event. A description
    /// only exists on a pull request, so anywhere else `--body-file` is needed; it replaces the
    /// event.
    PrBody {
        /// A file with the description to check.
        #[arg(long, value_name = "PATH")]
        body_file: Option<PathBuf>,
    },
    /// Check that a pull request touching a protected path has the label `approved`, given for
    /// the content it has now.
    ///
    /// Only runs under GitHub Actions for a pull request, with `GH_TOKEN` and
    /// `GITHUB_REPOSITORY` set: it reads and changes the labels and comments of the pull request.
    /// Run from the base commit, it reads `gate/protected-paths.toml` there.
    Approval,
    /// Run every check that needs no pull request, in order, and print one verdict table.
    ///
    /// Runs `tools`, `fmt`, `lints`, `commit-msg`, `clippy`, `docs`, `deny`, `test`, `ac-trace`,
    /// `python`, `data-licences` and `results` with the same code as their subcommands (the CI
    /// jobs run this command too), and goes on after a check fails. It leaves out `pr-title`,
    /// `pr-body` and `approval`. When a tool is not the pinned version, nothing but `tools` runs,
    /// because versions decide verdicts. Exit code 1 when any check failed.
    ///
    /// `--only` and `--skip` choose checks (`tools` is always the first check); when a pull
    /// request or the working tree changes only paths no check reads, every selected check but
    /// `commit-msg`, `data-licences` and `results` is reported as not needed, except on a `phase/`
    /// branch (`docs/gate.md` §1).
    /// `python` is not needed on any branch when no Python file and no Python project file
    /// changed.
    Gate {
        /// Run only these checks, comma separated.
        #[arg(long, value_delimiter = ',', value_parser = gate::parse_selectable, conflicts_with = "skip")]
        only: Vec<Check>,
        /// Run every check except these, comma separated.
        #[arg(long, value_delimiter = ',', value_parser = gate::parse_selectable)]
        skip: Vec<Check>,
    },
    /// Run `pr-title` and `pr-body` and print one table.
    Pr,
    /// Watch a pull request and print one line whenever its state changes, until it is merged or
    /// closed.
    ///
    /// Meant for Monitor: every line is flushed as it is written. Exit code 0 when the pull
    /// request ended, 1 when there is no pull request to watch (with `--after-merge`: also when
    /// the pull request is still open).
    PrWatch(PrWatchArgs),
    /// Check or apply the repository settings: the ruleset, the merge settings and the labels
    /// kept in `gate/` (`docs/gate.md` §6).
    Github {
        /// The repository as `owner/name`. Default: `GITHUB_REPOSITORY`, else the URL of the
        /// remote `origin`.
        #[arg(long, global = true, value_name = "OWNER/NAME")]
        repo: Option<String>,
        #[command(subcommand)]
        action: GithubAction,
    },
}

/// The arguments of `pr-watch`.
#[derive(Args)]
struct PrWatchArgs {
    /// The pull request. Default: the one of the branch that is checked out.
    pr: Option<u64>,
    /// Seconds between two polls (at least 10).
    #[arg(long, default_value_t = watch::DEFAULT_INTERVAL.as_secs(), value_parser = clap::value_parser!(u64).range(watch::MIN_INTERVAL.as_secs()..))]
    interval: u64,
    /// Watch the checks of a merged pull request until they finish.
    #[arg(long)]
    after_merge: bool,
}

#[derive(Subcommand)]
enum GithubAction {
    /// Compare the repository on GitHub with `gate/ruleset-main.json` and
    /// `gate/repo-settings.toml` and report every difference.
    ///
    /// Only reads. `gh` takes its token from `GH_TOKEN`, or else uses the login it has stored.
    /// Settings that the token cannot read are reported as not checked.
    Check,
    /// Change the repository on GitHub to match `gate/ruleset-main.json` and
    /// `gate/repo-settings.toml`: create or replace the ruleset, patch the merge settings and
    /// set the labels.
    ///
    /// This changes security settings of the live repository. Run it only after Jann has agreed.
    Apply,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_logging();
    match run(&cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            // `{error}`, not `{error:#}`: the alternate form adds the chain of sources, and
            // `Error::Io` already has its source in its own message, so it would be said twice.
            // Nothing is lost, because no error here is wrapped by anyhow: `run` folds the
            // cause into the message where it adds context.
            // `write_error` marks every line, so no text of an error can start a workflow command.
            // If stderr is closed there is nobody left to tell.
            let _ = report::write_error(&mut std::io::stderr(), &error);
            ExitCode::from(2)
        }
    }
}

/// Runs a cargo check over the whole workspace: the standalone subcommands never narrow to the
/// gate package.
fn cargo_workspace(
    check: Check,
    root: &Path,
    ci: Option<&ci::CiEvent>,
    out: &mut dyn Write,
) -> xtask::Result<Verdict> {
    cargo_cmds::run(check, root, ci, Packages::Workspace, out)
}

/// Runs the subcommand and says whether it passed.
fn run(cli: &Cli) -> anyhow::Result<bool> {
    let root = cli.root.clone().unwrap_or_else(default_root);
    tracing::debug!(root = %root.display(), "repository root");
    // The cause goes into the message, so that the plain `{error}` of `main` shows it.
    let ci = ci::from_env()
        .map_err(|error| anyhow::anyhow!("cannot read the GitHub Actions event: {error}"))?;
    let shared = Shared::new();
    let mut out = std::io::stdout().lock();
    // One arm per subcommand. A built check reads `<module>::run(&root, ci.as_ref(), &mut out)?`;
    // the checks that read code (`lints`, `ac-trace`) also take `&shared`, the view built on first
    // use.
    let verdict: Verdict = match &cli.command {
        Command::Tools {
            print_install_spec: true,
            checks,
            ..
        } => return print_install_spec(&root, checks, &mut out),
        Command::Tools {
            print_pin: Some(name),
            ..
        } => return print_pin(&root, name, &mut out),
        Command::Tools { install, .. } => {
            if *install {
                tools::install_missing(&root, &mut out)?;
            }
            tools::run(&root, ci.as_ref(), &mut out)?
        }
        Command::Fmt => cargo_workspace(Check::Fmt, &root, ci.as_ref(), &mut out)?,
        Command::Clippy => cargo_workspace(Check::Clippy, &root, ci.as_ref(), &mut out)?,
        Command::Test => cargo_workspace(Check::Test, &root, ci.as_ref(), &mut out)?,
        Command::Docs => cargo_workspace(Check::Docs, &root, ci.as_ref(), &mut out)?,
        Command::Deny => cargo_workspace(Check::Deny, &root, ci.as_ref(), &mut out)?,
        Command::Lints => lints::run(&root, ci.as_ref(), &shared, &mut out)?,
        Command::AcTrace { phase: None } => ac_trace::run(&root, ci.as_ref(), &shared, &mut out)?,
        Command::AcTrace { phase } => ac_trace::run_phase(&root, *phase, &shared, &mut out)?,
        Command::Python => python::run(&root)?,
        Command::DataLicences => data_licences::run(&root)?,
        Command::Results => results::run(&root)?,
        Command::Needs { checks } => {
            return Ok(needs::run(&root, ci.as_ref(), checks, &mut out)?);
        }
        Command::CommitMsg {
            base: None,
            head: None,
            branch: None,
        } => commit_msg::run(&root, ci.as_ref(), &mut out)?,
        Command::CommitMsg { base, head, branch } => {
            let git = Git::new(&root);
            let range = commit_msg::local_range(&git, base.as_deref(), head.as_deref())?;
            let branch = commit_msg::branch_kind(&git, branch.as_deref())?;
            let known_acs = commit_msg::known_acs(&root)?;
            commit_msg::check(&git, &range, &branch, &known_acs)?
        }
        Command::PrTitle { title: None, .. } => pr_title::run(&root, ci.as_ref(), &mut out)?,
        Command::PrTitle {
            title: Some(title),
            branch,
        } => {
            let branch = commit_msg::branch_kind(&Git::new(&root), branch.as_deref())?;
            pr_title::check_title(title, &branch, None)
        }
        Command::PrBody { body_file: None } => pr_body::run(&root, ci.as_ref(), &mut out)?,
        Command::PrBody {
            body_file: Some(path),
        } => check_body_file(&root, path)?,
        Command::Approval => approval::run(&root, ci.as_ref(), &mut out)?,
        Command::Gate { only, skip } => {
            let selection = gate::Selection {
                only: only.clone(),
                skip: skip.clone(),
            };
            let outcome = gate::run(&root, ci.as_ref(), &selection, &mut out)?;
            return finish(
                &outcome.verdicts,
                outcome.every_because.as_deref(),
                ci.is_some(),
                &mut out,
            );
        }
        Command::Pr => {
            let verdicts = gate::run_pr(&root, ci.as_ref(), &mut out)?;
            return finish(&verdicts, None, ci.is_some(), &mut out);
        }
        Command::PrWatch(args) => return run_pr_watch(&root, args, &mut out),
        Command::Github { repo, action } => match action {
            GithubAction::Check => settings::run_check(&root, repo.as_deref())?,
            GithubAction::Apply => settings::run_apply(&root, repo.as_deref())?,
        },
    };
    report::emit(&verdict, ci.is_some(), &mut out)?;
    Ok(verdict.passed())
}

/// `pr-watch`: resolves the pull request, then polls it until it ends. Says whether it ended.
fn run_pr_watch(root: &Path, args: &PrWatchArgs, out: &mut dyn Write) -> anyhow::Result<bool> {
    // Read first, so that a checkout without the list fails before GitHub is asked.
    let required = match Desired::load(root).and_then(|desired| desired.required_contexts()) {
        Ok(required) => required,
        Err(error) => return cannot_watch(out, &error),
    };
    let github = match GhCli::for_checkout(root, None) {
        Ok(github) => github,
        Err(error) => return cannot_watch(out, &error),
    };
    let git = Git::new(root);
    let pr = match watch::resolve_pr(&github, &git, args.pr) {
        Ok(Ok(pr)) => pr,
        Ok(Err(reason)) => {
            watch::write_line(out, &reason)?;
            return Ok(false);
        }
        Err(error) => return cannot_watch(out, &error),
    };
    let options = watch::Options {
        pr,
        interval: std::time::Duration::from_secs(args.interval),
    };
    let outcome = if args.after_merge {
        watch::after_merge::watch(&github, &mut watch::RealSleeper, &options, out)?
    } else {
        let mut conflicts = watch::GitConflicts { git };
        watch::watch(
            &github,
            &mut conflicts,
            &mut watch::RealSleeper,
            &options,
            &required,
            out,
        )?
    };
    match outcome {
        watch::Outcome::Ended => Ok(true),
        watch::Outcome::NotMerged(_) => Ok(false),
        watch::Outcome::NotFound(reason) => {
            watch::write_line(out, &reason)?;
            Ok(false)
        }
    }
}

/// The one line that says the watch could not start, on stdout where Monitor reads it.
fn cannot_watch(out: &mut dyn Write, error: &Error) -> anyhow::Result<bool> {
    watch::write_line(out, &watch::cannot_watch(error))?;
    Ok(false)
}

/// `tools --print-install-spec`: the cargo tools of `gate/tools.toml` as one line
/// `name@version,…`, all of them or only those the `checks` need. Only that line goes to stdout:
/// the setup action captures it. The line is empty when no cargo tool is needed.
fn print_install_spec(root: &Path, checks: &[Check], out: &mut dyn Write) -> anyhow::Result<bool> {
    let pins = tools::load_pins(root)?;
    let spec = if checks.is_empty() {
        tools::install_spec(&pins)
    } else {
        tools::install_spec_for(&pins, checks)
    };
    writeln!(out, "{spec}")?;
    Ok(true)
}

/// `tools --print-pin`: the pinned version of one tool and nothing else: the workflows capture it.
fn print_pin(root: &Path, name: &str, out: &mut dyn Write) -> anyhow::Result<bool> {
    let pins = tools::load_pins(root)?;
    writeln!(out, "{}", tools::pin_version(&pins, name)?)?;
    Ok(true)
}

/// The verdict of `pr-body` for the description in the file at `path`, instead of the event's.
fn check_body_file(root: &Path, path: &Path) -> anyhow::Result<Verdict> {
    let template = pr_body::read_template(root)?;
    let body = std::fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(pr_body::check_body(&template, Some(&body)))
}

/// Publishes the verdicts of a multi-check run under GitHub Actions, with why no check was skipped
/// as docs-only when the gate says so, and says whether all passed.
fn finish(
    verdicts: &[Verdict],
    every_because: Option<&str>,
    in_ci: bool,
    out: &mut dyn Write,
) -> anyhow::Result<bool> {
    if in_ci {
        report::publish(verdicts, every_because, out)?;
    }
    Ok(verdicts.iter().all(Verdict::passed))
}

/// The workspace root: the parent of the directory this xtask was built from.
fn default_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map_or_else(|| manifest_dir.to_path_buf(), Path::to_path_buf)
}

/// Logs to stderr, filtered by `XTASK_LOG` (default: warnings and errors).
fn init_logging() {
    let filter = EnvFilter::builder()
        .with_env_var("XTASK_LOG")
        .with_default_directive(LevelFilter::WARN.into())
        .from_env_lossy();
    // A subscriber that is already installed is as good as ours.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .with_target(false)
        .without_time()
        .try_init();
}

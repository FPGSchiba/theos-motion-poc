# Contributing to theos-motion-poc

The same rules apply to everyone who changes this repo: Claude in its work sessions (see also
`CLAUDE.md`) and Jann. What a change must pass is in `docs/gate.md`. This file is protected: changes
wait for Jann.

## 1. Branches

`main` is protected: no direct pushes, no force pushes, squash merges only.

| Branch | Use |
|---|---|
| `spec/PNN-<slug>` | The phase spec of phase PNN |
| `phase/PNN-<slug>` | The implementation of phase PNN |
| `gate/<slug>` | Changes to the gate (CI, xtask, lints) |
| `docs/<slug>` | Documentation outside a phase: contracts, decisions, results |
| `fix/<slug>` | A fix outside a phase |

One branch, one pull request. Delete the branch after merging (GitHub does this automatically).

When `pr-watch` says `BEHIND` or `CONFLICT`, merge `origin/main` into the branch, resolve and push.
Never rebase a pushed branch.

## 2. Commits

Every commit follows [Conventional Commits 1.0](https://www.conventionalcommits.org/en/v1.0.0/).

```text
<type>(<scope>)<!>: <summary>

<body: why the change is needed, wrapped at 100 columns>

<footers>
```

**Types:** `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `build`, `ci`, `chore`, `revert`.

**Scopes:** `contracts`, `sim`, `clips`, `viewer`, `bridge`, `trainer`, `metrics`, `tasks`, `cli`,
`xtask`, `gate`, `spec`, `docs`, `results`. Leave the scope out only when a change spans the whole
repo.

**Summary:** imperative mood, lower case, no full stop, at most 72 characters.

**Footers**

| Footer | When |
|---|---|
| `Refs: MP-02.1, MP-02.4` | The acceptance criteria this commit works on |
| `Phase: P02` | Commits on a phase branch |
| `BREAKING CHANGE: …` | A changed contract version or command |
| `Co-authored-by: Claude …` | Every commit written by Claude |

Each commit on a branch should build and pass the tests on its own.

## 3. Pull requests

- **Title** = the squash commit on `main` = a Conventional Commit that ends with the phase:
  `feat(sim): doll and world (P02)`. Spec PRs: `docs(spec): doll and world (P02)`. Gate and docs PRs
  end with `(gate)` or `(docs)` instead of a phase.
- **Description:** the template in `.github/pull_request_template.md`, every section filled.
- **Size:** one phase per pull request. Gate, spec, contract, decision and results changes go in
  their own pull requests.
- **Merging:** pull requests that touch no protected path merge automatically when every check is
  green. Pull requests that touch a protected path (`docs/gate.md` §5) wait until Jann adds the label
  `approved`.

## 4. Tests

- Test first (superpowers:test-driven-development). A test that proves an acceptance criterion
  carries `// AC: <id>` in Rust or `# AC: <id>` in Python (`docs/gate.md` §4).
- Tests need no network and no motion data. Tests that need a downloaded clip or a GPU are marked
  `#[ignore = "needs <what>"]` (Python: `@pytest.mark.needs("<what>")`) and run on request.
- Training in tests is a smoke run only, at most a few minutes in CI.

## 5. Documentation

Documentation under `docs/` (except `docs/plans/`, `docs/status.md` and `docs/results/`), this file,
`CLAUDE.md` and `.claude/` are protected. Decisions are recorded in `docs/decisions/`. Acceptance
criteria and result limits change only in `docs/specs/00-umbrella.md`. Results are written by
commands (umbrella G12).

## 6. Language and files

English everywhere. README files are named README. UTF-8 and LF for every text file we write.

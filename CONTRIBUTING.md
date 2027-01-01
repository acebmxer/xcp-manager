# Contributing to xcp-manager

Thanks for helping. A few rules keep pull requests easy to merge.

## Reporting a bug or asking for a feature

Open an issue and pick **Bug report** or **Feature request**. Fill in the
version and logs sections; they are usually what a fix depends on.

## Open pull requests against `dev`, not `main`

All work lands on `dev` first. `main` only receives `dev` when a release is
cut, and after that `dev` is moved forward to match `main` automatically. A
pull request merged straight into `main` breaks that step, so it will be
retargeted to `dev` before it is merged.

When you open the pull request, set **base** to `dev`. If you already opened
it against `main`, click **Edit** next to the title and change the base branch.

Start your branch from the current `dev`:

```bash
git fetch origin
git switch -c my-fix origin/dev
```

Code on `dev` can differ a lot from `main`. Check that what you are fixing
still looks the same on `dev`.

## Before you open it

```bash
cargo clippy --locked --all-targets -- -D warnings -A clippy::all -D clippy::correctness -D clippy::suspicious
cargo test --locked
(cd helper-vm && ruff check . && python3 -m unittest discover -s tests)
```

CI runs the same checks on each push, with ShellCheck and shfmt on the shell scripts,
`cargo audit` and a security scan of the files. A pull request into `main`, and a manual run, also builds
every package and installs and starts it on the distros it is for
(`scripts/smoke_test.sh`); a release or a beta builds them too.

Please don't run `cargo fmt` or `ruff format` over existing code: fixes from Simple VM
Manager are still brought in, and a new layout would make them stop fitting.

- Add a test for a bug fix that fails without the fix.
- Add user-facing changes to the **Unreleased** section of
  [CHANGELOG.md](CHANGELOG.md), in the style of the entries already there.
- Keep one change per pull request. If a fix closes an issue, write
  `Fixes #<number>` in the description.

## Releases

Nobody makes a release or a tag by hand.

- **Beta.** On GitHub: Actions, **Release**, **Run workflow**, branch `dev`. The
  title is required and must be the exact tag, `v<version>-beta.<n>` (n is one above
  the last beta of that version); with any other title the run stops before it
  builds and says which one it wants.
- **Stable.** Set the version in `Cargo.toml` and move `[Unreleased]` into a dated
  section on `dev`, then merge `dev` into `main`. GitHub makes a **draft** release
  `v<version>` with that section as its notes. Read it and publish it; publishing
  creates the tag. Without a dated section for the version, or when it is already
  tagged, no draft is made.

# Contributing to lanbeam

Thanks for taking the time to contribute! 🎉

## Ground rules

- Be respectful and constructive.
- Prefer small, focused pull requests over large rewrites.
- Discuss big changes in an issue before writing code.

## Development setup

```sh
git clone https://github.com/Akul1a/lanbeam
cd lanbeam
cargo build
cargo test
```

The project targets stable Rust and must build cleanly on Linux (glibc and musl).
Before pushing, run:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Coding conventions

- No `unwrap()` in non-test code; propagate errors through `crate::error::Result`.
- Keep modules aligned with the existing layout under `src/`.
- Write readable code; clarity beats cleverness.

## Commit messages

Use short imperative subjects, e.g. `server: stream folder archives`.

## Submitting a pull request

1. Fork and branch off `main`.
2. Add tests where it matters and make sure `cargo test` is green.
3. Open a PR using the template; describe what changed and why.
4. A maintainer will review. Releases are cut from `main` with a semver tag.

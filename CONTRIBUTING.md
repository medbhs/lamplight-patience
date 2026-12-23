# Contributing

Bug reports, ideas, translations of the documentation and code are all welcome. For anything large,
open an issue first so nobody's work is wasted.

## Making a change

1. Set up the tools described in [BUILDING.md](BUILDING.md).
2. Keep rules in `src/klondike.rs` and `src/spider.rs`, geometry in `src/layout.rs`, and anything
   about windows in `src/app.rs`. The rules must not know that a window exists.
3. Add a test for every rule you change.
4. Run what CI runs:

        cargo fmt --check
        cargo clippy --all-targets -- -D warnings
        cargo test

5. Describe the change in `CHANGELOG.md` under *Unreleased*.

If you change dependencies, run `python3 packaging/third-party-licenses.py`. If you change the
icon, run `cargo run --example icons`.

## Artwork and sound

Submit only work you made yourself, or that is under a licence allowing redistribution and
modification, and list it in [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md). **Do not submit files
extracted from, traced from or modelled on another game.** They cannot be accepted, however old
the game is.

## Licence

Contributions are accepted under the project's [MIT License](LICENSE). By opening a pull request
you confirm that you have the right to offer your work under it.

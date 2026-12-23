# Asset attribution

Every picture and sound in this project was made for it and is under the MIT License, like the code.

| Asset | Where it comes from |
|---|---|
| Card faces, numerals, suits, court cards (moth, moon, sun) | Drawn as SVG by `src/art.rs` |
| Card backs (Lantern, Moth, Ember) | Drawn as SVG by `src/art.rs` |
| Application icon, all sizes | `src/art.rs`, exported by `examples/icons.rs` |
| Table backgrounds | Gradients in `ui/main.slint` |
| Sound effects | Synthesised from noise and sine waves by `src/sound.rs` |
| Screenshots, `docs/social-preview.png` | Pictures of this program |

## Not made here

| Item | Owner and licence |
|---|---|
| Inter font, embedded in the program by Slint as a fallback | The Inter Project Authors, SIL Open Font License 1.1 |
| "Made with Slint" logo in the About screen | SixtyFPS GmbH, shown as Slint's licence requires |

Text is otherwise drawn with fonts already on the player's system. Rust dependencies are listed
in `THIRD_PARTY_LICENSES.md`.

## What the project does not contain

There are no files, pictures, sounds, text or code from any commercial card game. `.gitignore`
blocks the file types such material usually arrives in, and CI rejects them. The rules of Klondike
and Spider are traditional and belong to nobody.

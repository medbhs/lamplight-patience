<p align="center"><img src="packaging/icons/hicolor/128x128/apps/lamplight-patience.png" alt="" width="96"></p>
<h1 align="center">Lamplight Patience</h1>
<p align="center">Klondike and Spider patience for the Linux desktop.</p>

![A game of Klondike](docs/screenshots/klondike.png)

Two complete solitaire card games in one small native program, written in Rust. The cards, table,
animation and sounds are original: the court cards are a moth, a moon and a sun, and when you win
the cards drift away like paper lanterns.

- **Klondike**, drawing one or three cards, with standard, Vegas or no scoring
- **Spider** with one, two or four suits
- Drag cards, double-click them, or play from the keyboard
- Unlimited undo and redo, hints, and **Ctrl+A** to play one useful move for you
- Numbered deals you can replay, and statistics for each game
- Three tables, three card backs, sound and animation you can turn off
- No adverts, no account, no network access

| | |
|---|---|
| ![Spider](docs/screenshots/spider.png) | ![Winning](docs/screenshots/win.png) |
| ![Choosing a game](docs/screenshots/home.png) | ![Options](docs/screenshots/options.png) |

## Install

Packages for 64-bit Intel and AMD computers are attached to each release on the
[Releases page](https://github.com/medbhs/lamplight-patience/releases).

**AppImage**, for most distributions:

    chmod +x Lamplight_Patience-*.AppImage
    ./Lamplight_Patience-*.AppImage

**Debian package**, for Ubuntu 22.04, Debian 12 or newer. Remove it with `sudo apt remove lamplight-patience`.

    sudo apt install ./lamplight-patience_*_amd64.deb

**Flatpak**. Remove it with `flatpak uninstall io.github.medbhs.LamplightPatience`.

    flatpak install ./Lamplight_Patience-*.flatpak

To build it yourself, see [BUILDING.md](BUILDING.md).

## Play

| Action | Mouse | Key |
|---|---|---|
| Move cards | drag, or double-click for the best place | |
| Play one useful move | | Ctrl+A |
| Deal from the stock | click it | D or Space |
| Send every possible card home (Klondike) | right-click | |
| Undo, redo | Undo button | Z, Ctrl+Y |
| Hint | Hint button | H |
| New game, restart | New, Restart | N or F2, R |
| Finish a Klondike game that cannot be lost | Finish button | F |
| Sound on or off | Options | M |
| Help, back | Help button | F1, Esc |

**Klondike.** Build columns downward in alternating warm and cool suits, and build each suit from
ace to king on the right. Only a king may fill an empty column.

**Spider.** Build columns downward in any suit, but only runs of one suit move together. A full run
from king to ace leaves the table. Every column needs a card before you can deal.

<details>
<summary>Scoring</summary>

- **Klondike, standard:** +10 to a foundation, +5 from waste to column, +5 for turning a card over,
  −15 for taking a card back from a foundation. Recycling the stock costs 100 when drawing one, or
  20 from the third time when drawing three. When timed, −2 every ten seconds and a bonus for
  quick wins.
- **Klondike, Vegas:** −52 to start and +5 a card, with one pass through the stock (draw one) or
  three (draw three).
- **Spider:** 500 to start, −1 for each move, undo or redo, +100 for each completed run.
</details>

<details>
<summary>How Ctrl+A chooses</summary>

It plays exactly one move and never deals. Klondike prefers safe foundation moves, then uncovering
cards, then other foundation moves, the waste card and rearrangements. Spider prefers finishing a
run, then uncovering cards, then longer runs of one suit, then tidying columns. Repeated presses
never go in circles.
</details>

From a terminal, `lamplight-patience --spider --deal 42` opens a particular deal.

## Troubleshooting

| Problem | Try |
|---|---|
| No sound | Install `pipewire-bin`, `pulseaudio-utils` or `alsa-utils`. The game plays through whichever it finds. |
| The window stays blank or does not open | Start it with `SLINT_BACKEND=winit-software lamplight-patience` to draw without the graphics card. |
| The AppImage complains about FUSE | Run it with `--appimage-extract-and-run`. |
| The dock shows "Unknown" for the AppImage | GNOME takes names from installed launchers. Use the Debian or Flatpak package, or a tool that integrates AppImages. |
| My game was lost when I closed the window | Games in progress are not saved yet. Closing counts as a loss. |
| Start afresh | Delete `~/.config/lamplight-patience`. |

## How it is built

| File | Role |
|---|---|
| `src/game.rs` | The `Game` trait: piles, legal moves, hints, undo, score |
| `src/klondike.rs`, `src/spider.rs` | The rules, with no knowledge of a window |
| `src/layout.rs` | Pure geometry: where each card lies at a given window size |
| `src/app.rs` | Input, animation, clock and dialogs |
| `src/art.rs`, `src/sound.rs` | Cards drawn as SVG and sounds synthesised, all in code |
| `src/store.rs` | Settings and statistics as text files |
| `ui/` | The [Slint](https://slint.dev) interface, which paints what it is told and reports input |

The game state changes at once and the picture catches up, so animation can never affect the rules.
Tests play thousands of whole games, and a driver wins both games in the real window.

## Contributing

Bug reports and improvements are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and the
[code of conduct](CODE_OF_CONDUCT.md). Report security problems as described in [SECURITY.md](SECURITY.md).

## Licence

[MIT](LICENSE), for the code, artwork and sounds alike. Dependencies keep their own licences, listed in
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md); [ASSET_ATTRIBUTION.md](ASSET_ATTRIBUTION.md)
says where every asset comes from. Made with [Slint](https://slint.dev), used under its
royalty-free licence.

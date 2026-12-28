# MoBe Capsize

A solitaire for Windows and Android where you can turn whole columns of cards upside down. The rules were found by a computer search through 13,620 solitaire rule sets.

![A short-deck deal in MoBe Capsize, with one boat already capsized](docs/screenshot.png)

## Download

**Windows:** get the latest `MoBeCapsize-…-windows-x64.exe` from [Releases](https://github.com/MoBeReal/mobe-capsize/releases). There's nothing to install: put it anywhere and double-click it. Windows may warn about an unknown publisher the first time, because the program isn't digitally signed: choose **More info**, then **Run anyway**.

**Android:** open the `MoBeCapsize-…-android.apk` from the same page. Android asks once to allow installing apps from your browser. You need Android 8 or later and a 64-bit phone or tablet.

![A deal on a tablet held sideways](docs/tablet.png)

## How to play

- Every card is face up. Only the card at the front of a column can move.
- It goes on the next card **up or down in the same suit** (6♥ on 5♥ or 7♥), or into an empty column.
- **Four times per deal you can turn a whole column over**, so that its buried end comes to the front. Each flip capsizes one of your four boats.
- Foundations build from the ace up, by suit. Cards go there by themselves.
- **Par** is the fewest flips that can win the deal. Win at par for a perfect game.

There are two decks, **Short** (ace to 9) and **Full** (52 cards), and levels from Calm (1 flip) to Storm (all 4). The header shows whether the cards in front of you can still be won.

Under **Game** you'll also find the **daily challenge**, **past challenges**, **deal by number** to send a deal to a friend, **practice mode** with unlimited flips, and **review**, which shows the moves that cost you.

## Controls

| Action | Mouse or touch | Keyboard |
|---|---|---|
| Move a card | Drag it, or click it to send it to the best place | Arrows, then Enter or Space |
| Turn a column over | Click the arrows above it, or right-click the column | F |
| Undo, redo | **Undo**, **Redo** | U, Y |
| Hint | **Hint** | H |
| Send cards home (with auto-move off) | **Auto** | A |
| New game, restart, review | **Game** | N, R, V |
| Pause, music, sound effects | Buttons at the top | P, M, S |
| How to play | **?** | F1 |

## Updates

The game looks for a newer version on GitHub when it starts and offers it once. A yellow dot on the Settings button is the reminder. **Settings** can look right away, or turn this off.

## Your data

On Windows, the game in progress, settings and statistics are in `%APPDATA%\MoBe Capsize`. On Android they're in the app's own storage, which uninstalling erases. Nothing about you or your games is sent anywhere.

## Build

Install [Rust](https://rustup.rs), then:

```
cargo run --release
```

See [DEVELOPING.md](docs/DEVELOPING.md) for Android, the solver, the code and releases.

## License

[MIT](LICENSE). The look and much of the window code come from [MoBe Solitaire](https://github.com/MoBeReal/mobe-solitaire). The fonts have their own licenses, in `assets/`.

# MoBe Capsize

A solitaire for Windows and Android, written in Rust, where you can turn whole columns of cards upside down. The rules were found by a computer search through 13,620 solitaire rule sets. The look, sounds and most of the window code come from [MoBe Solitaire](https://github.com/MoBeReal/mobe-solitaire).

![A short-deck deal in MoBe Capsize, with one boat already capsized](docs/screenshot.png)

## Download

Get the latest `MoBeCapsize-…-windows-x64.exe` from [Releases](https://github.com/MoBeReal/mobe-capsize/releases). There's nothing to install: put it anywhere and double-click it. Windows may warn about an unknown publisher the first time, because the program isn't digitally signed: choose **More info**, then **Run anyway**.

### Android

The same release page has `MoBeCapsize-…-android.apk`, for phones and tablets with Android 8 or later (64-bit ARM, which is nearly all of them). Download it on the phone and open it; Android asks for permission to install apps from your browser the first time. It only uses the internet to look for updates.

![A deal on a phone](docs/phone.png)

Tap a card to send it to the best place, or drag it. Tap the arrows above a column to turn it over. Back closes a panel.

Turn the phone or tablet sideways to play wide, with the buttons down the right side. (Android's auto-rotate has to be on.)

![A deal on a tablet held sideways](docs/tablet.png)

With **Card style** on **Auto** (in Settings), the cards have pips and pictures like a real deck on a tablet, and large corners on a phone, where they're smaller.

### Updates

The game looks for a newer version on this page when it starts, and offers it once. After that, a yellow dot on the Settings button is the reminder. **Settings** shows which version you have; press it to look for updates yourself, or to turn off looking at the start.

- On **Windows**, the game downloads the new version, takes its own place and restarts. The file keeps its name, even if that has an older version number in it.
- On **Android**, it downloads the new version and Android asks you to confirm. The first time, it also asks you to allow the game to install apps. Then the game closes: open it again to play on.

Your game in progress, settings and statistics are kept. Versions before 0.7.0 can't update themselves, so download 0.7.0 by hand.

## Build it yourself

```
cargo run --release
```

On Windows, the program is written to `target\release\mobe-capsize.exe`. It's a single file that needs nothing else. The first build needs an internet connection.

- `cargo run --release -- --seed 2026` replays a deal, with the last deck you played.
- `cargo test` runs the tests.

On Linux, install the ALSA development package first (`libasound2-dev` on Ubuntu).

The Android app is the same program, with a small Java part around it, in the `android` folder. GitHub builds it with `android/build.sh`. To see the phone's layout in a window on a computer, set `CAPSIZE_PHONE` to a size first, for example `540x1065`, or `1065x540` for a phone held sideways. For a tablet, also set `CAPSIZE_DENSITY` to the number of pixels in one of Android's units: `1280x752` with a density of `1`, for example.

## Rules

The first time you open the game, a guided deal of three moves shows how it works. It's under **Game** later on.

- Every card is face up. Only the card at the front of a column can move.
- It goes on the next card **up or down in the same suit** (6♥ on 5♥ or 7♥), or into an empty column.
- **Four times per deal you can turn a whole column over**, so that its buried end comes to the front. Each flip capsizes one of your four boats.
- Foundations build from the ace up, by suit. Cards go there by themselves as soon as they can, which never costs you the win.
- **Par** is the fewest flips that can win the deal. Win at par for a perfect game.

There are two decks: **Short** (ace to 9, seven columns) and **Full** (52 cards, ten columns). Pick a level under **Game**: Calm deals need 1 flip, Choppy 2, Rough 3 and Storm all 4. **Any** is a deal of any kind that can be won. The **daily challenge** is a Choppy short deal, the same for everyone.

**Practice mode** (under **Game**) gives you unlimited flips. You can turn it on in the middle of a game, for example when you've run out; Undo takes that back. Practice games don't count as wins, and the daily challenge always starts with four flips.

**Past challenges** (under **Game**) is a calendar of the daily challenges since December 2026. You can still play the ones you missed, but the streak only counts challenges won on their own day.

**Deal by number** plays any deal again. The same number and deck always give the same cards, so you can send one to a friend: **Copy** and **Paste** do the typing, and after a win, **Copy result** makes a challenge of it.

**Review** goes through your moves with the solver. It lists each one that cost an extra flip or lost the win, with a better move, and lets you go back and play on from there. It can also play the best solution on the table.

## Controls

| Action | Mouse | Keyboard |
|---|---|---|
| Move a card | Drag it, or click it to send it to the best place | Arrows, then Enter or Space to pick up and put down |
| Turn a column over | Click the arrows above it, or right-click the column | F (the column in focus, or under the mouse) |
| Undo, redo | **Undo**, **Redo** (unlimited) | U or Ctrl+Z, Y or Ctrl+Y |
| Hint | **Hint** | H |
| Send cards home (with auto-move off) | **Auto** | A |
| New game, restart deal | **Game** | N, R |
| Review the game | **Game** | V |
| Pause, music, sound effects | Buttons at the top | P, M, S |
| How to play, and how the game was found | **?** | F1 (Esc goes back) |

The header shows whether the cards in front of you can still be won. If a move loses the win, the Undo button lights up. To play without knowing, turn off **Show if winnable** in Settings. Following the hints always wins with the fewest flips still possible; in a lost position, Hint says how many Undos take you back.

If starting another game would throw away one in progress, the game asks first. Statistics are kept for each deck and level, and count the wins without hints.

The game in progress (with its Undo moves), settings and statistics are kept in `%APPDATA%\MoBe Capsize` on Windows, and in the app's own storage on Android. On a computer, set `CAPSIZE_DIR` to use another folder.

## The solver

The game is small enough to settle completely, so "Winnable", "Can't be won" and par are exact answers rather than estimates. A test compares the solver with a plain search that tries every move.

## Code

- `src/game.rs`: the rules, table layout and saved games.
- `src/solver.rs`: par, hints, finding deals of each level, and what each move of a game cost.
- `src/main.rs`: the window: input, animation and drawing the table.
- `src/board.rs`: card sizes and positions.
- `src/draw.rs`, `src/cards.rs`: cards, boats and icons, all drawn from shapes.
- `src/guide.rs`: the "How to play" page, styled like the web version.
- `src/panels.rs`, `src/settings.rs`: the panels; settings and statistics.
- `src/review.rs`: looking back over a game, and stepping through it on the table.
- `src/saved.rs`: the game in progress as text.
- `src/updates.rs`, `src/windows.rs`: the version, and updating to a newer one.
- `src/effects.rs`, `src/sound.rs`: particles, the win cascade, music and sounds.
- `src/icon.rs`, `build.rs`: the icon.
- `src/android.rs`, `android/`: the Android app: its small Java part (which also does the updating there), and the script that builds it.
- `assets/`: the fonts (DejaVu Sans Bold; Lilita One and Nunito Sans for the "How to play" page) and their licences.

## License

[MIT](LICENSE). The bundled fonts have their own licences, in `assets/`.

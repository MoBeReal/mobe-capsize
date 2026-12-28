# Developing MoBe Capsize

Written in Rust with [macroquad](https://macroquad.rs).

- `cargo run --release -- --seed 2026` replays a deal, with the last deck you played.
- `cargo test --release` runs the tests.
- Set `CAPSIZE_DIR` to keep saved games in another folder while trying things out.
- On Linux, install the ALSA development package first (`libasound2-dev` on Ubuntu).

## Android

It's the same program with a small Java part around it, in `android/`. GitHub builds it with `android/build.sh`, whose first lines say what it needs.

To see the phone layout on a computer, set `CAPSIZE_PHONE` to a size, such as `540x1065`, or `1065x540` for a phone held sideways. For a tablet, also set `CAPSIZE_DENSITY` to the number of pixels in one of Android's units: `1280x752` with a density of `1`, for example.

## Signing

Android only installs an update signed with the same key as the installed app. Releases are signed with the repository secret `ANDROID_KEY`: the password, a colon, and the key file as Base64. Never commit the key, and keep a backup.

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

## Releases

1. Set the version in `Cargo.toml`, run `cargo build` so that `Cargo.lock` follows, and commit.
2. Push, then push a matching tag, such as `v0.7.1`.

GitHub builds the `.exe` and the `.apk` and publishes them. It stops if the tag doesn't match the version. Keep the endings of the file names, because the updater looks for them.

# Installing ffxiii-logo-hold

ffxiii-logo-hold is one Rust program, `src/ffxiii-logo-hold/main.rs`, that uses only Rust's standard
library and X11.

## What it needs

- Final Fantasy XIII from Steam, app 292120, run with Proton at 1280x720 or larger.
- Rust and cargo to build it, such as Arch's `rust` package, `libx11`, and `logger` from util-linux.
- [with-refresh-rate](../with-refresh-rate/installing.md) in the game's launch options, which starts
  it as `ffxiii-logo-hold 2200`.

## Where it goes

cargo builds it and puts the program in `~/.local/bin/ffxiii-logo-hold`, with its own records of the
install in `~/.local/.crates.toml` and `~/.local/.crates2.json`. Run from the root of a clone of
arch-desktop, and again after a `git pull`:

```bash
cargo install --path src/ffxiii-logo-hold --root ~/.local
```

## What it does

- It waits for the game's own window, past the launcher. When all four corners of the window turn
  white, it pauses the game's process for 2200 milliseconds and lets it go on, once per start.
- It gives up 40 seconds after the window came up. A shell started beside it lets the game go on
  should ffxiii-logo-hold be ended during the pause.
- It logs what it did to the journal, read with:

  ```bash
  journalctl --user -t ffxiii-logo-hold
  ```

In two starts from Steam the logo stood at full brightness for 2.67 and 2.62 seconds, and the
opening film followed as usual. That was at 1280x720, 30 FPS and 120 Hz, under Proton Experimental
on Plasma 6.8.4 on Wayland. Other sizes and frame rates have not been tried.

## Removing it

```bash
cargo uninstall --root ~/.local ffxiii-logo-hold
```

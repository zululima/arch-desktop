# Installing steam-screenshot-key

steam-screenshot-key is one Rust program, `src/steam-screenshot-key/main.rs`, that uses only Rust's
standard library, X11 and Valve's Steam library.

## What it needs

- Rust and cargo to build it, such as Arch's `rust` package, and `libx11` and `libxi`.
- ImageMagick 7, whose `magick` writes the JPEG, and `logger` from util-linux.
- [with-refresh-rate](../with-refresh-rate/installing.md), which starts it beside a game and ends
  it.
- A 64-bit `libsteam_api.so`, which is Valve's and not in this repository. A game with a Linux
  version often ships one. The one in Hollow Knight: Silksong has been tried. The one in
  Counter-Strike 2 has the same calls and has not been tried, and Proton 9.0's is too old.
- For the controller, read access to its `/dev/input/event*` file, which systemd's udev rules give
  the user at the seat.

## Where it goes

The program looks for `libsteam_api.so` in its own folder, so both go in
`~/.local/lib/steam-screenshot-key/`, with a link in `~/.local/bin`. Run from the root of a clone of
arch-desktop, and again after a `git pull`:

```bash
cargo build --release --locked --manifest-path src/steam-screenshot-key/Cargo.toml && \
  install -D src/steam-screenshot-key/target/release/steam-screenshot-key \
    ~/.local/lib/steam-screenshot-key/steam-screenshot-key && \
  mkdir -p ~/.local/bin && \
  ln -sfn ../lib/steam-screenshot-key/steam-screenshot-key ~/.local/bin/steam-screenshot-key
```

This lists the libraries your games have:

```bash
find ~/.local/share/Steam/steamapps/common -name libsteam_api.so
```

Copy one of them beside the program, such as Silksong's:

```bash
cp ~/.local/share/Steam/steamapps/common/"Hollow Knight Silksong"/*_Data/Plugins/libsteam_api.so \
  ~/.local/lib/steam-screenshot-key/
```

## Starting it for a game

Turn Steam's overlay off for the game in its properties in Steam. Its launch options then hold this,
with your home folder, screen and refresh rate:

```text
DISABLE_VK_LAYER_VALVE_steam_overlay_1=1 /home/you/.local/bin/with-refresh-rate DP-2 120 %command%
```

The variable keeps out the part of the overlay that Steam loads even when the overlay is off
([issue 13948](https://github.com/ValveSoftware/steam-for-linux/issues/13948)), and
with-refresh-rate starts steam-screenshot-key when it finds it.

## What it does

- It takes a picture only while a window of that game has the keyboard. It makes no sound and shows
  no notice.
- It is told of every key pressed while the game runs, as Steam's overlay is, and acts on F12 alone.
- R2 with the PS button held is the combination Steam itself uses. It has been tried with presses
  sent by a program, not yet with a hand on a controller.
- It writes the picture to `~/.cache/steam-screenshot-key`, hands it to Steam and deletes it.
- It logs each picture to the journal, read with:

  ```bash
  journalctl --user -t steam-screenshot-key
  ```

It has been tried with Final Fantasy XIII under Proton Experimental on Plasma 6.8.4 on Wayland,
where the game's window runs in Xwayland.

## Removing it

```bash
rm -r ~/.local/bin/steam-screenshot-key ~/.local/lib/steam-screenshot-key
```

The pictures it added stay in Steam.

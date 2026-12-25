# Installing plasma-undim

plasma-undim is a bash script, `src/plasma-undim/plasma-undim`, that a systemd user service,
`src/plasma-undim/plasma-undim.service`, keeps running in the graphical session. A small Rust
program, `src/plasma-undim/idle-events.rs`, tells it when input comes back after a minute without
any. KDE marks [bug 513809](https://bugs.kde.org/show_bug.cgi?id=513809) fixed in Plasma 6.8.4,
which still leaves the dimming at 30%, as [comment
57](https://bugs.kde.org/show_bug.cgi?id=513809#c57) reports, so it stays until a later release is
seen to fix it.

## What it needs

- KDE Plasma 6 on Wayland. It has been tried on Plasma 6.8.4 with three monitors.
- `kscreen-doctor`, which reads and sets each output's dimming, and `gdbus`, which watches for
  unlocks. Plasma brings both: on Arch Linux they come from `libkscreen` and `glib2`.
- A compositor that offers ext-idle-notify-v1, as KWin does. Version 2 of it counts input alone,
  so a video that keeps the screen awake does not hide that you came back.
- Rust and cargo to build idle-events, such as Arch's `rust` package.

## Where it goes

cargo builds idle-events and puts it in `~/.local/bin/idle-events`, with its own records of the
install in `~/.local/.crates.toml` and `~/.local/.crates2.json`. The script goes in the same folder,
`~/.local/bin/plasma-undim`, since it runs the idle-events beside it, and the unit in
`~/.config/systemd/user/plasma-undim.service`. Run from the root of a clone of arch-desktop, and
again after a `git pull`:

```bash
cargo install --path src/plasma-undim --root ~/.local && \
  install -m 755 src/plasma-undim/plasma-undim ~/.local/bin/plasma-undim && \
  install -D -m 644 src/plasma-undim/plasma-undim.service \
    ~/.config/systemd/user/plasma-undim.service && \
  systemctl --user daemon-reload && \
  systemctl --user enable --now plasma-undim.service
```

## What it does

It acts on three events: the displays coming back on, which it reads from
`kscreen-doctor --dpms show` every 5 seconds, since KWin has no signal for it; an unlock, from the
`ActiveChanged` signal of `org.freedesktop.ScreenSaver`; and input after a minute idle, from
idle-events. 3 seconds after each, and again 17 seconds later, it reads `kscreen-doctor -o` and sets
each output whose dimming is below 100% back to 100% with `kscreen-doctor output.NAME.dimming.100`,
and logs a line that names the outputs and the event to the service's journal:

```bash
journalctl --user -u plasma-undim.service
```

`plasma-undim --once` does the same right away and exits.

## What it changes

Only KWin's dimming of the outputs it finds stuck. It leaves the brightness alone, and PowerDevil
still dims the screens for idle as set in System Settings, since plasma-undim acts only once you
are back, when PowerDevil should have undone its own dimming. It reads `kscreen-doctor`'s text
output, so a later Plasma that words it differently stops it from finding stuck outputs.

## Earlier work

[kde-undim-on-unlock](https://github.com/v1ld/kde-undim-on-unlock), which
[comment 23](https://bugs.kde.org/show_bug.cgi?id=513809#c23) on the bug links, came first, and
plasma-undim's first version followed it. It is a Python script that checks one output, DP-1 unless
told another, 2, 6, 20 and 45 seconds after an unlock or after input that follows 15 seconds idle.

## Removing it

```bash
systemctl --user disable --now plasma-undim.service && \
  rm ~/.config/systemd/user/plasma-undim.service ~/.local/bin/plasma-undim && \
  systemctl --user daemon-reload && \
  cargo uninstall --root ~/.local idle-events
```

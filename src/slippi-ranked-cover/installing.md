# Installing slippi-ranked-cover

slippi-ranked-cover is one Rust program, `src/slippi-ranked-cover/main.rs`, that a systemd user
service runs at each login and a timer runs every day at 08:00 UTC, when Slippi's free ranked days
start and end.

## What it needs

- Melee as a non-Steam game in Steam from Arch's `steam` package, whose files are in
  `~/.local/share/Steam`. The shortcut starts Slippi's Dolphin itself, a file whose name starts with
  `Slippi`, and has pictures of its own, set with Steam's custom artwork.
- `magick` and `fc-match`, from Arch's `imagemagick` and `fontconfig`, and a bold font, Noto Sans
  when it is installed.
- Rust and cargo to build it, such as Arch's `rust` package.

## Where it goes

cargo builds it and puts the program in `~/.local/bin/slippi-ranked-cover`, with its own records of
the install in `~/.local/.crates.toml` and `~/.local/.crates2.json`. The units go in
`~/.config/systemd/user`. Run from the root of a clone of arch-desktop, and again after a `git pull`:

```bash
cargo install --locked --path src/slippi-ranked-cover --root ~/.local && \
  install -D -m 644 -t ~/.config/systemd/user \
    src/slippi-ranked-cover/slippi-ranked-cover.service \
    src/slippi-ranked-cover/slippi-ranked-cover.timer && \
  systemctl --user daemon-reload && \
  systemctl --user enable --now slippi-ranked-cover.service slippi-ranked-cover.timer
```

Then restart Steam, which reads the pictures when it starts.

## What it changes

The portrait cover, the wide one and the page's background of each Slippi shortcut, `<app id>p`,
`<app id>` and `<app id>_hero` in `~/.local/share/Steam/userdata/<user>/config/grid`. The portrait
gets three lines on a dark band at its bottom. The wide one gets one line, and its picture moves up
by about a tenth so that the title stays in view. The background gets three lines in a box right of
its middle, where Steam shows it at any window size. The logo and the icon stay as they are.

It first copies each picture to the same path under `~/.local/state/slippi-ranked-cover` and draws
every date from that copy. A picture you set later in Steam has no mark of the program's in its
comment, so the next run takes it as the new one to draw on.

The dates come from the first free day and the four-day step in Slippi Launcher v2.15.2, built into
the program. If Slippi changes them, the dates are wrong until `free_day` in `main.rs` is changed
too. While Steam stays open past the end of a free day, it can go on showing that day.

What it drew, and any error, is in the service's journal:

```bash
journalctl --user -u slippi-ranked-cover.service
```

## Removing it

The copies go back in place of the drawn pictures, and Steam shows them from its next start:

```bash
systemctl --user disable --now slippi-ranked-cover.timer slippi-ranked-cover.service && \
  rm ~/.config/systemd/user/slippi-ranked-cover.service \
    ~/.config/systemd/user/slippi-ranked-cover.timer && \
  systemctl --user daemon-reload && \
  cp -r ~/.local/state/slippi-ranked-cover/. ~/.local/share/Steam/userdata/ && \
  rm -r ~/.local/state/slippi-ranked-cover && \
  cargo uninstall --root ~/.local slippi-ranked-cover
```

# Installing resource-tray

resource-tray is one Rust program, `src/resource-tray/main.rs` with its icon in `icon.rs` beside it,
that a systemd user service, `src/resource-tray/resource-tray.service`, keeps running in the
graphical session.

## What it needs

- KDE Plasma 6. It has been tried on Plasma 6.8.4 on Wayland.
- Plasma's System Monitor and its network counter, `/usr/lib/ksysguard/ksgrd_network_helper`. On
  Arch Linux they come from `plasma-systemmonitor` and `libksysguard`. Without the counter the
  network row gives the total alone.
- An NVIDIA card with NVIDIA's driver for the GPU row, which is left out without one.
- Rust and cargo to build it, such as Arch's `rust` package.

## Where it goes

cargo builds the program and puts it in `~/.local/bin/resource-tray`, with its own records of the
install in `~/.local/.crates.toml` and `~/.local/.crates2.json`. The unit goes in
`~/.config/systemd/user/resource-tray.service`. Run from the root of a clone of arch-desktop, and
again after a `git pull`:

```bash
cargo install --locked --path src/resource-tray --root ~/.local && \
  install -D -m 644 src/resource-tray/resource-tray.service \
    ~/.config/systemd/user/resource-tray.service && \
  systemctl --user daemon-reload && \
  systemctl --user enable resource-tray.service && \
  systemctl --user restart resource-tray.service
```

`resource-tray --print` prints the tooltip's text once, 10 seconds after it starts, and exits.

## How it counts

Every 10 seconds it adds up what each program's processes used since the last count, and names up to
three programs a row, fewer when long names fill the row.

- CPU: 100% is every processor thread busy.
- RAM: 100% is all of the PC's memory. A program's share is what only it holds, in memory or swap,
  which stopping it frees. Memory it shares with others and memory on the graphics card are not in
  it.
- GPU: the share of the card's time that NVIDIA's driver gives for each process.
- Disk: the percentage is the time the busiest disk spent working, and the programs' figures are the
  MiB/s they read and write. Linux hides those of other users' processes, such as root's, so they
  are in the row's total and not named. Disks on USB are in neither the percentage nor the total,
  but Linux counts a program's bytes over all disks, so its figure can be more than the total.
- Network: the percentage is of what the network cable can carry one way, and Wi-Fi gets none. The
  programs' figures are MiB/s, from Plasma's counter. Traffic it cannot tie to a process is in the
  total and not named.

The icon comes up when a row reaches 70% and shows the highest. It turns red at 90%. A row keeps its
color until it falls 10 points below where the color began, so the icon goes once every row is under
60%.

The tooltip keeps one size, so that it does not jump while its figures change: its widest line is
filled with blanks to one width, and the programs are cut to fit it. The widths are those of Noto
Sans, Plasma's default font, and a wider font can still wrap. Its colors are picked for a dark theme
and are pale on a light one.

A program goes by its own name in place of the one that runs it: a Windows game's instead of Wine's,
a script's instead of Python's.

## Removing it

```bash
systemctl --user disable --now resource-tray.service && \
  rm ~/.config/systemd/user/resource-tray.service && \
  systemctl --user daemon-reload && \
  cargo uninstall --root ~/.local resource-tray
```

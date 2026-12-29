# Installing rustdesk-one-screen

rustdesk-one-screen is one Rust program, `src/rustdesk-one-screen/main.rs` with `rustdesk.rs` and
`screens.rs` beside it, that a systemd user service keeps running in the graphical session. Nothing
needs root.

## What it needs

- KDE Plasma 6 on Wayland, whose `kscreen-doctor` reads and changes the screens.
- The RustDesk Flatpak, run by the `rustdesk-server.service` of
  [rustdesk-start-hidden](../rustdesk-start-hidden/installing.md).
- `timeout` from coreutils, `pkill` from procps-ng and `notify-send` from libnotify.
- Rust and cargo to build it, such as Arch's `rust` package.

It has been tried on Plasma 6.8.4 with three virtual screens and a stand-in that writes the log
lines of RustDesk 1.5.5, not yet with a real connection.

## Where it goes

cargo builds the program and puts it in `~/.local/bin/rustdesk-one-screen`, with its own records of
the install in `~/.local/.crates.toml` and `~/.local/.crates2.json`. The unit goes in
`~/.config/systemd/user/rustdesk-one-screen.service`. Run from the root of a clone of arch-desktop,
and again after a `git pull`:

```bash
cargo install --locked --path src/rustdesk-one-screen --root ~/.local && \
  install -D -m 644 src/rustdesk-one-screen/rustdesk-one-screen.service \
    ~/.config/systemd/user/rustdesk-one-screen.service && \
  systemctl --user daemon-reload && \
  systemctl --user enable rustdesk-one-screen.service && \
  systemctl --user restart rustdesk-one-screen.service
```

Installed while someone is connected, it changes nothing until they disconnect. It then restarts
RustDesk once, since RustDesk keeps the wide picture until it quits. Updating it while someone is
connected brings all the screens back at once, so do that at the desk.

X11 apps, such as Steam, come out small on an enlarged screen unless KDE scales them. This has KDE
scale them, which makes them a little soft while the screen is enlarged and changes nothing at 100%:

```bash
kwriteconfig6 --notify --file kdeglobals --group KScreen --key XwaylandClientsScale --type bool false
```

## Changing the size

The scale is the program's one argument, 1.75 when it is left out. For another, put it after the
program's name in the unit, as in `ExecStart=%h/.local/bin/rustdesk-one-screen 1.5`, then run:

```bash
systemctl --user daemon-reload && systemctl --user restart rustdesk-one-screen.service
```

## What it does

- RustDesk's log says when it has let someone in. The program then pauses RustDesk, turns every
  screen but the one with priority 1 off, enlarges that one and lets RustDesk go on, about a quarter
  of a second later on the virtual screens. RustDesk then asks the portal for a picture, and with
  one screen on it gets that screen alone.
- It does so for every device that connects to control or view the screen.
- When the last connection is closed on the other side, the screens come back at once. After one
  that broke off, they come back 30 seconds later, so a laptop that reconnects finds them as it left
  them. It checks that they are back, asks up to 5 times, and shows a notification if they are not.
- The layout to put back is in `~/.local/state/rustdesk-one-screen.json` while the screens are
  switched. After a crash or a restart of the PC in the middle, the program puts it back when it
  starts.
- When RustDesk got its picture before the screens had switched, it restarts RustDesk, which ends
  that connection. Connecting again then shows one screen.
- If a newer RustDesk words its log another way, the program does nothing and RustDesk shows all
  screens as before.

Its own log:

```bash
journalctl --user -u rustdesk-one-screen
```

## Removing it

```bash
systemctl --user disable --now rustdesk-one-screen.service && \
  rm ~/.config/systemd/user/rustdesk-one-screen.service && \
  systemctl --user daemon-reload && \
  cargo uninstall --root ~/.local rustdesk-one-screen
```

This gives X11 apps KDE's default scaling again:

```bash
kwriteconfig6 --notify --file kdeglobals --group KScreen --key XwaylandClientsScale --delete
```

# Installing steam-shader-tray

What the tray puts where for the current user, and how each part comes out
again. A coding agent such as Claude Code can install or remove it from this
page, in a clone of arch-desktop, from whose root the paths below are.

## What goes where

| File | From | What it is |
| --- | --- | --- |
| `~/.local/bin/steam-shader-tray` | `src/steam-shader-tray/steam-shader-tray`, mode 755 | The tray itself, a Python 3 script. |
| `~/.local/share/steam-shader-tray/icons/` | the three SVG files in `src/steam-shader-tray/icons/` | The icons the tray and its tooltip show. |
| `~/.config/steam-shader-tray/pause-during` | written on the first install only | The [pause list](how-it-works.md#pause-list), empty apart from a comment saying what goes in it. |
| `~/.config/autostart/steam-shader-tray.desktop` | written on install | Starts the tray at login. |
| `~/.local/state/steam-shader-tray/state.json` | written by the tray | What it has read from Steam's logs and the commands of Steam's shader passes. |

The autostart entry holds this, with `~` written out as the full home folder,
since a desktop entry does not expand it:

```text
[Desktop Entry]
Type=Application
Name=Steam shader tray icon
Comment=Shows when Steam processes shaders, so Play is not pressed too early
Exec=~/.local/bin/steam-shader-tray
Icon=~/.local/share/steam-shader-tray/icons/steam-shader-tray-busy.svg
Terminal=false
X-KDE-autostart-phase=2
```

After the files are in place, start the tray detached from the terminal, as
`setsid -f ~/.local/bin/steam-shader-tray`.

## Updating

Stop the running tray first, then put the files in place again. The pause list
and the state file stay. The tray owns the D-Bus name `local.SteamShaderTray`
on the session bus, so its process ID is what
`org.freedesktop.DBus.GetConnectionUnixProcessID` returns for that name.

## A line from an older version

The version of 2026-11-25 added `bShaderAlwaysProcessWhenRunningGame 1` to
Steam's `~/.local/share/Steam/steam_dev.cfg`. With it, Steam's desktop window
showed "Something went wrong while displaying this content" each time a
non-Steam game started. Delete that line wherever it is found, and restart
Steam after that.

## Removing it

Stop the tray, then delete `~/.local/bin/steam-shader-tray`, the folders
`~/.local/share/steam-shader-tray`, `~/.config/steam-shader-tray` and
`~/.local/state/steam-shader-tray`, and the autostart entry. Take out the
older version's Steam line above too, if it is there.

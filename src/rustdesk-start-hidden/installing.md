# Installing rustdesk-start-hidden

What rustdesk-start-hidden puts where, what it changes and how each part comes out again. A coding
agent such as Claude Code can install, update or remove it from this page, in a clone of
arch-desktop, from whose root the paths below are. Nothing needs root. It needs Plasma 6 and the
RustDesk Flatpak, `com.rustdesk.RustDesk`, and has run on Plasma 6.8.4 with RustDesk 1.5.5.

## What goes where

| File | From | What it is |
| --- | --- | --- |
| `~/.local/share/kwin/scripts/rustdesk-start-hidden/` | a copy of `src/rustdesk-start-hidden/package/` | The KWin script. |
| `~/.config/systemd/user/rustdesk-server.service` | `src/rustdesk-start-hidden/systemd/` | Runs RustDesk with no argument at login, and again 5 s after it quits for any reason. |
| `~/.config/systemd/user/rustdesk-tray.service` | `src/rustdesk-start-hidden/systemd/` | Runs the tray icon, which RustDesk started with no argument leaves out. It starts and stops with `rustdesk-server.service`. |

## What it changes

- `kwriteconfig6 --file kwinrc --group Plugins --key rustdesk-start-hiddenEnabled true`, then
  `qdbus6 org.kde.KWin /KWin reconfigure`, turns the script on.
- `systemctl --user daemon-reload`, then `systemctl --user enable --now rustdesk-server.service
  rustdesk-tray.service`, starts RustDesk now and at every login.
- `flatpak permission-set kde-authorized remote-desktop com.rustdesk.RustDesk yes` lets RustDesk
  control the desktop through KDE's remote desktop portal with no dialog, on Plasma 6.3 and newer.
- `flatpak override --user --talk-name=org.kde.StatusNotifierWatcher
  --filesystem=xdg-run/tray-icon:create com.rustdesk.RustDesk` lets the tray icon register with
  Plasma's tray and put its picture where Plasma reads it. Without the first, Plasma shows a
  second, blurry icon, and without the second an empty slot.

## Checking it

`systemctl --user restart rustdesk-server.service` brings RustDesk back with its window minimized,
no entry on the taskbar and one RustDesk icon in the tray. Its log,
`~/.local/share/logs/RustDesk/rustdesk_rCURRENT.log`, has a line starting the rendezvous mediator
once it can take sessions.

## Updating

Copy `src/rustdesk-start-hidden/package/` over the installed folder. KWin reads a script's code only
when it loads it, so `qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript
rustdesk-start-hidden`, then `qdbus6 org.kde.KWin /KWin reconfigure`, starts the new code.
`diff -r src/rustdesk-start-hidden/package ~/.local/share/kwin/scripts/rustdesk-start-hidden` shows
whether the installed copy is the clone's. After a unit changed, copy it again and run
`systemctl --user daemon-reload`.

## Removing it

- `systemctl --user disable --now rustdesk-tray.service rustdesk-server.service`, delete the two
  unit files, then `systemctl --user daemon-reload`.
- `kwriteconfig6 --file kwinrc --group Plugins --key rustdesk-start-hiddenEnabled --delete`, then
  `qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript rustdesk-start-hidden`, which
  stops the script at once, and delete its folder.
- `flatpak permission-remove kde-authorized remote-desktop com.rustdesk.RustDesk` takes back the
  portal's permission, and `flatpak override --user --reset com.rustdesk.RustDesk` the two
  overrides, together with any other user override of RustDesk.

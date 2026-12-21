# Installing steam-friends-at-login

What it puts where for the current user, what it does and how it comes out again. A coding agent
such as Claude Code can install or remove it from this page, in a clone of arch-desktop, from whose
root the paths below are.

## What it needs

- Steam installed natively in `~/.local/share/Steam`, signing in to friends when it starts. The
  script reads that sign-in from `~/.local/share/Steam/logs/webhelper_js.txt`.
- KDE Plasma 6, whose KWin answers calls to its window runner, `/WindowsRunner` on the session bus.
  The script finds the library window and raises it through it with `busctl`.
- `jq`, `pgrep` and `ps` from procps-ng, GNU `date` and `awk`, and a systemd user session.

## What goes where

| File | From | What it is |
| --- | --- | --- |
| `~/.local/bin/steam-friends-at-login` | `src/steam-friends-at-login/steam-friends-at-login`, mode 755 | The script, in POSIX shell. It runs until logout. |
| `~/.config/autostart/steam-friends-at-login.desktop` | written on install | Starts the script at login. |

In the clone, the script goes in place with:

```bash
install -Dm 755 src/steam-friends-at-login/steam-friends-at-login \
  ~/.local/bin/steam-friends-at-login
```

The autostart entry holds this, with `/home/you` written as the full home folder, since a desktop
entry does not expand `~`:

```ini
[Desktop Entry]
Type=Application
Name=Steam library and friends list
Comment=Opens the Steam library and friends list each time Steam has signed in
Exec=/home/you/.local/bin/steam-friends-at-login
Icon=steam
Terminal=false
X-KDE-autostart-phase=2
```

Plasma runs the entry as the systemd user unit
`app-steam\x2dfriends\x2dat\x2dlogin@autostart.service`, which systemd makes from the entry at
login. To start it at once instead:

```bash
systemctl --user daemon-reload && systemctl --user start 'app-steam\x2dfriends\x2dat\x2dlogin@autostart.service'
```

## What it does

- Every 3 seconds it looks for the oldest process named `steam`, the one Steam's launcher started.
- A Steam process counts once, when Steam's log shows that it signed in to friends after the process
  started: a line with `friendsui FriendStore Init:` and `CM logged on`.
- It then asks Steam for the library with `steam steam://open/games`, up to 6 times, 5 seconds
  apart, until KWin lists a window titled Steam, since at login Steam can drop the first request.
- Once Firefox has a window, or after 60 seconds, it activates the library through KWin's window
  runner, since Firefox can open over it at login.
- Then it asks Steam for the friends list with `steam steam://open/friends`.
- A Steam process over 5 minutes old when the script first sees it, as when the script starts again
  while Steam runs, keeps its windows as they are. So does one that has not signed in by then.
- While a game runs, it waits, and asks for the windows once no game runs, if that Steam still runs.
  A game Steam starts runs in a systemd user scope named `app-steam-app<id>-<pid>.scope`. The
  pattern `melee-dolphin-*` is the author's launcher for Melee, which runs Dolphin in a systemd user
  service of its own, outside Steam.
- It logs what it did to the journal, read with:

  ```bash
  journalctl --user -t steam-friends-at-login
  ```

- With `STEAM_FRIENDS_DRY_RUN=1` it prints the commands instead of sending them, until stopped with
  Ctrl+C:

  ```bash
  STEAM_FRIENDS_DRY_RUN=1 ~/.local/bin/steam-friends-at-login
  ```

## What it changes

Nothing on disk. It writes no file and changes no Steam setting. It sends only `steam://` requests
to the running Steam and window activations to KWin.

## Updating

Put the script in place again as above, then restart its unit. The restart opens the windows again
only when Steam started less than 5 minutes before.

```bash
systemctl --user restart 'app-steam\x2dfriends\x2dat\x2dlogin@autostart.service'
```

## Removing it

Stop the unit, then delete the script and the autostart entry:

```bash
systemctl --user stop 'app-steam\x2dfriends\x2dat\x2dlogin@autostart.service'
```

```bash
rm ~/.config/autostart/steam-friends-at-login.desktop ~/.local/bin/steam-friends-at-login
```

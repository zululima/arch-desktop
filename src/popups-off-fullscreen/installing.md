# Installing popups-off-fullscreen

What popups-off-fullscreen puts where, what it changes and how each part comes out again. A coding
agent such as Claude Code can install, update or remove it from this page, in a clone of
arch-desktop, from whose root the paths below are. Nothing needs root. It needs Plasma 6 on Wayland
and two or more screens, and has run on Plasma 6.8.4 with three side by side.

## What goes where

| File | From | What it is |
| --- | --- | --- |
| `~/.local/share/kwin/scripts/popups-off-fullscreen/` | a copy of `src/popups-off-fullscreen/package/` | The KWin script. |

## What it changes

- `kwriteconfig6 --file kwinrc --group Plugins --key popups-off-fullscreenEnabled true`, then
  `qdbus6 org.kde.KWin /KWin reconfigure`, turns the script on, now and at every login.
- `kwriteconfig6 --notify --file plasmanotifyrc --group DoNotDisturb --key WhenFullscreen false`
  lets Plasma show popups while a fullscreen window has the focus. Without it there is no popup to
  move, apart from critical ones.

## Checking it

`sleep 5; notify-send -t 10000 Test`, with a window made fullscreen on the popups' screen before the
5 s are up, shows the popup on another screen. It moves back when the window leaves fullscreen
before the popup's 10 s are up.

## Updating

Copy `src/popups-off-fullscreen/package/` over the installed folder. KWin reads a script's code only
when it loads it, so `qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript
popups-off-fullscreen`, then `qdbus6 org.kde.KWin /KWin reconfigure`, starts the new code.
`diff -r src/popups-off-fullscreen/package ~/.local/share/kwin/scripts/popups-off-fullscreen` shows
whether the installed copy is the clone's.

## Removing it

- `kwriteconfig6 --file kwinrc --group Plugins --key popups-off-fullscreenEnabled --delete`, then
  `qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript popups-off-fullscreen`, which
  stops the script at once, and delete its folder.
- `kwriteconfig6 --notify --file plasmanotifyrc --group DoNotDisturb --key WhenFullscreen --delete`
  brings back Plasma's default, no popups but critical ones during fullscreen.

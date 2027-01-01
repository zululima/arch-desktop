# Installing with-refresh-rate

with-refresh-rate is one bash script, `src/with-refresh-rate/with-refresh-rate`.

## What it needs

- KDE Plasma 6, whose `kscreen-doctor` lists and switches the screen's modes. It has been tried on
  Plasma 6.8.4 on Wayland.
- `jq`, `logger` from util-linux, and for Plutonium `pgrep` from procps-ng.

## Where it goes

Run from the root of a clone of arch-desktop, and again after a `git pull`:

```bash
install -Dm 755 src/with-refresh-rate/with-refresh-rate ~/.local/bin/with-refresh-rate
```

## Using it for a Steam game

This prints each screen's name, such as `DP-2`, and the refresh rates it has at each size:

```bash
kscreen-doctor -o
```

The game's launch options in Steam then hold this, with your home folder, screen and rate:

```text
/home/you/.local/bin/with-refresh-rate DP-2 120 %command%
```

Anything the launch options already set, such as `WINEDLLOVERRIDES=d3d9=n,b`, goes before it.

## What it does

- It switches the screen to the mode with that rate at the size the screen has now. When there is
  none, the game runs with the screen as it is.
- For Plutonium, a client for older Call of Duty games that opens a launcher first, it switches when
  a game starts and back when that game ends, so the launcher runs with the screen as it is. The
  Steam entries for its Zombies games are in
  [https://github.com/zululima/zombies-ps3-purist](https://github.com/zululima/zombies-ps3-purist).
- When the game ends, it switches back, checks that the screen did, and asks up to 5 times. An end
  signal does not stop it before that, since Steam can pass on more than one when a game is ended by
  force.
- It exits with the game's exit code, or 143 after an end signal.
- It logs each switch to the journal, read with:

  ```bash
  journalctl --user -t with-refresh-rate
  ```

## What it starts beside some games

Each helper runs only when it is installed in `~/.local/bin`, or in the folder `STEAM_GAME_HELPERS`
names, and ends with the game:

- [steam-screenshot-key](../steam-screenshot-key/README.md), for a game whose launch options hold
  `DISABLE_VK_LAYER_VALVE_steam_overlay_1=1`.
- ffxiii-logo-hold, for Final Fantasy XIII, from
  [https://github.com/zululima/ffxiii-ps3-purist](https://github.com/zululima/ffxiii-ps3-purist).

While Plutonium runs, KWin also hides a mouse pointer that has not moved for 3 seconds, unless its
Hide Cursor effect was on before.

## What it changes

The screen's mode, and for Plutonium the keys `HideOnTyping` and `InactivityDuration` in the
`Effect-hidecursor` group of `~/.config/kwinrc`. It takes both keys out again when the game ends.

## Removing it

Take it out of each game's launch options first, since a game does not start without it there. Then:

```bash
rm ~/.local/bin/with-refresh-rate
```

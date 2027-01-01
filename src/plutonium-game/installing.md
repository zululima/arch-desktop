# Installing plutonium-game

plutonium-game is one bash script, `src/plutonium-game/plutonium-game`. A second one beside it,
`plutonium-map-status`, is optional and names the Zombies map in Steam's status.

## What it needs

- Plutonium's `plutonium.exe` in Steam as a non-Steam game that runs with Proton, signed in. It has
  been tried with GE-Proton10-34.
- `logger` from util-linux and `realpath` from coreutils.
- For the map in the status, also `pgrep` from procps-ng and `gzip`.

## Where it goes

Run from the root of a clone of arch-desktop, and again after a `git pull`:

```bash
install -Dm 755 src/plutonium-game/plutonium-game ~/.local/bin/plutonium-game
```

## Setting up an entry

This prints the folder of the Plutonium entry you have. The number after `compatdata/` is its ID:

```bash
ls -d ~/.local/share/Steam/steamapps/compatdata/*/pfx/drive_c/users/steamuser/AppData/Local/Plutonium
```

Add the same `plutonium.exe` to Steam once more, name the new entry after the game and give it the
Proton version of the first one. Its launch options then hold this, with your home folder and ID:

```text
/home/you/.local/bin/plutonium-game t6zm 1234567890 %command%
```

`t5sp` is Black Ops, whose menu holds Zombies, and `t6zm` is Black Ops II Zombies. The script has
been tried with these two. Anything the first entry's launch options set, such as
[with-refresh-rate](../with-refresh-rate/README.md), goes before it.

## Showing the map

Steam's status is the name of the entry that started last, and an entry's name cannot change while
it runs. So each map has an entry of its own, which starts when the map loads and ends with it:

1. Install the second script beside the first. `plutonium-game` starts it once it is there:

   ```bash
   install -Dm 755 src/plutonium-game/plutonium-map-status ~/.local/bin/plutonium-map-status
   ```

2. Print the 17 entries, each with its app ID, its map and its name:

   ```bash
   ~/.local/bin/plutonium-map-status entries
   ```

3. Close Steam and add them to `userdata/<your ID>/config/shortcuts.vdf` in Steam's folder, each
   with exactly that app ID and name, the program `"/home/you/.local/bin/plutonium-map-status"` in
   its quotes, and `show` and the map as launch options, such as `show zombie_moon`. The app ID
   comes from the program's path and the name, so a script moved elsewhere needs new entries.
   Entries added in Steam's own window have not been tried.

Hidden entries work too, and stay out of the library's list. What Steam does at a map without an
entry has not been tried. The round is not shown: neither game logs it by itself, and Steam would
need an entry for every map and round.

## What it does

- It points Proton at the first entry's folder and shader cache, so nothing is signed in, set or
  downloaded twice.
- It starts `plutonium.exe`, which updates Plutonium and opens the launcher. 7 seconds after the
  launcher opens it hands over `plutonium://play/` and the game's name, and once more when no game
  has started 25 seconds later.
- It does that inside the container Steam runs Proton in. Black Ops II hangs at its console window
  when the address comes from a container other than the launcher's.
- When no game starts, the launcher stays open, and its Play button works as before.
- Once the game has been gone for 5 seconds, it closes the launcher if that is still open, so Steam
  stops showing the game as running.
- `plutonium-map-status` reads the game's own log, starts the entry of the map that loads and ends
  it when the map is left or the game is gone. The entry opens no window.
- Both log each step to the journal:

  ```bash
  journalctl --user -t plutonium-game
  ```

## What it changes

Nothing outside the first entry's folders, where Plutonium keeps its own files. While a map is
shown, its name stands in `$XDG_RUNTIME_DIR/plutonium-map-status`.

## Removing it

Remove the entries that use it from Steam first, since they do not start without it. Then:

```bash
rm ~/.local/bin/plutonium-game
```

The map in the status goes on its own, with its entries removed from Steam too:

```bash
rm ~/.local/bin/plutonium-map-status
```

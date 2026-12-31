# Installing plutonium-game

plutonium-game is one bash script, `src/plutonium-game/plutonium-game`.

## What it needs

- Plutonium's `plutonium.exe` in Steam as a non-Steam game that runs with Proton, signed in. It has
  been tried with GE-Proton10-34.
- `logger` from util-linux and `realpath` from coreutils.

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
- It logs each step to the journal:

  ```bash
  journalctl --user -t plutonium-game
  ```

## What it changes

Nothing outside the first entry's folders, where Plutonium keeps its own files.

## Removing it

Remove the entries that use it from Steam first, since they do not start without it. Then:

```bash
rm ~/.local/bin/plutonium-game
```

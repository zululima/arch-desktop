# Installing silksong-area-status

It is a bash script, `silksong-area-status`, and a mod for the game, `AreaFile.cs`, which
[BepInEx](https://github.com/BepInEx/BepInEx) loads. Nothing goes into the game's own folder.

## What it needs

- Silksong's Linux version from Steam. It has been tried with Silksong 1.1.33502.
- The .NET SDK, which compiles the mod. It has been tried with 10.0.
- `logger` from util-linux, `pgrep` from procps-ng, `gzip` and `realpath`.

## Where it goes

1. Download
   [BepInExPack Silksong](https://thunderstore.io/c/hollow-knight-silksong/p/silksong_modding/BepInExPack_Silksong/),
   unpack it and put two things from its `BepInExPack` folder, the folder `BepInEx` and the file
   `libdoorstop.so`, in `~/.local/share/silksong-area-status`.
2. Run this from the root of a clone of arch-desktop, and again after a `git pull`:

   ```bash
   install -Dm 755 src/silksong-area-status/silksong-area-status \
     ~/.local/bin/silksong-area-status &&
     dotnet build -c Release src/silksong-area-status/area-file.csproj \
       -p:BaseIntermediateOutputPath="$HOME/.cache/silksong-area-status/" \
       -o ~/.local/share/silksong-area-status/BepInEx/plugins
   ```

3. Put this in Silksong's launch options in Steam, with your home folder:

   ```text
   /home/you/.local/bin/silksong-area-status play %command%
   ```

## The Steam entries

Steam's status is the name of the entry that started last, and an entry's name cannot change while
it runs. So each area has an entry of its own. This prints all 40, each with its app ID, its area
and its name:

```bash
~/.local/bin/silksong-area-status entries
```

Close Steam and add them to `userdata/<your ID>/config/shortcuts.vdf` in Steam's folder, each with
exactly that app ID and name, the program `"/home/you/.local/bin/silksong-area-status"` in its
quotes, and `show` and the area as launch options, such as `show GREYMOOR`. The app ID comes from
the program's path and the name, so a script moved elsewhere needs new entries. Hidden entries work
too, and stay out of the library's list.

## What it does

- `play` loads the mod into the game alone, through environment variables. The mod writes the
  game's own name for the area to `~/.local/state/silksong-area-status/area` and changes nothing in
  the game.
- An area shows once you have been in it for 5 seconds, so a step over a border starts nothing.
- Each area starts a Steam entry, so Steam may tell your friends each time. That has not been tried.
- The areas and their names are the game's own. Three of its areas have no name in its texts, and
  there the status stays the game's.
- When two starts in a row end before the main menu, such as after an update that breaks the mod,
  the game starts without it until its next update, or until you delete
  `~/.local/state/silksong-area-status/failed`.
- It logs each step to the journal:

  ```bash
  journalctl --user -t silksong-area-status
  ```

## Removing it

Clear Silksong's launch options first, since the game does not start with them once the script is
gone, and remove the entries from Steam. Then:

```bash
rm -r ~/.local/bin/silksong-area-status ~/.local/share/silksong-area-status \
  ~/.local/state/silksong-area-status
```

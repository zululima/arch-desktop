# How steam-shader-tray works

<p align="center">
  <img src="assets/tray-tooltip.svg" alt="The tray icon and its tooltip while Steam processes the shaders of Grand Theft Auto IV" width="600">
</p>

The icon shows while a pass runs, until Steam has merged what the pass wrote,
and while the pause list holds a pass. The tooltip names the game, with Steam's
progress figures for a pass Steam runs, and the other games that have shaders
left. A game can have shaders left with no icon showing, while Steam has not
started its pass: Play may then process them first.

## Processing during games

When a game starts, Steam stops the background pass it is running and starts
no other until the game exits. While a game runs, the tray runs the pass of the
game whose shader work is the newest, once Steam has merged what its stopped
pass wrote:

- It runs `fossilize_replay` with the command line and shader cache settings
  Steam last used for that game, without Steam's progress and control
  channels, so the work lands in the same caches. Steam runs its passes in its
  runtime container, whose library and driver paths do not exist outside it,
  so the rest of the environment is the tray's own. For a game Steam has not
  processed since the tray started recording, it takes the latest pass of
  another game, with that game's shader folder swapped in.
- The pass runs at idle priority (`chrt --idle`), so it takes only processor
  time the game leaves free. It still shares the processor's cores and caches
  with the game, which can cost frames in a game that needs every one; the
  [pause list](#pause-list) is for those.
- The tray stops its pass within a second of the game exiting, of Steam
  starting a pass of its own, or of Play being pressed on the game it
  processes. Steam then runs its own pass, which reads the shader cache the
  tray's pass wrote to. Until that pass completes, Steam counts the game
  unfinished, and so does the tray.

The commands are kept in `~/.local/state/steam-shader-tray/state.json`, so the
tray can process a game during the first game after a restart too.

## Pause list

`~/.config/steam-shader-tray/pause-during` lists the Steam app IDs of the games
during which shader processing pauses, one per line, such as a game where every
frame counts. Installing creates it empty. A game's app ID is the number in
the address of its Steam store page.

While a listed game runs, the tray stops the shader processes, and it continues
them when the game exits or the tray quits. It starts no pass of its own while
a listed game runs. The tray reads the list every 5 seconds, so a change
applies without a restart.

## How it works

Every 5 seconds the tray looks for `fossilize_replay`, the program Steam
processes shaders with, and for `reaper SteamLaunch AppId=<app ID>`, the
program Steam starts each game with. It also reads the new lines of Steam's
`logs/shader_log.txt`:

- New pipeline files for a game, which Steam's log names `fozpipelines`, or a
  pass that starts, mark the game unfinished. Other new data, such as the NVIDIA
  driver's ready-made cache, needs no pass and marks nothing.
- A pass that completes marks the game done.
- A pass Steam stops ends without a completion, so the game stays unfinished.
- A game that exits with no pass started since its new shader data is marked
  done. Steam starts no pass at all for some new data, and Play runs what is
  left before the game starts, so such a game had nothing left.
- "Starting processing job for app" and "Destroyed compile job" bracket the
  time in which Steam works on a game's shader files, which goes on after the
  pass's processes have ended. A job with no log line for a minute counts as
  over.
- A game whose pass the tray itself completed is no longer listed as left while
  a game runs, though Steam checks it with a pass of its own later.
- Only installed Steam games are listed as unfinished, by the name in their
  `steamapps/appmanifest_<app ID>.acf`. A game drops out of the list once it
  is uninstalled, since Steam deletes its manifest.

While a pass of its own runs, the tray checks every second.

What it has read is kept in `~/.local/state/steam-shader-tray/state.json`,
since Steam starts a new log once the old one reaches 4 MB. On its first start
the tray knows only what Steam's current and previous logs hold.

The tray depends on the program names and the log lines above, which a Steam
update can change.

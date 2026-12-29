# with-refresh-rate

Runs a game on Linux with one screen at another refresh rate, such as 120 Hz for a game capped at
30 FPS, and switches the screen back when the game ends. Needs KDE Plasma 6 and `jq`.
[installing.md](installing.md) says how to put it in a game's Steam launch options, what it starts
beside some games and how to remove it.

```bash
with-refresh-rate DP-2 120 COMMAND
```

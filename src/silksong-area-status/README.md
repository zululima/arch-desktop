# silksong-area-status

Names the area of Hollow Knight: Silksong you are in in Steam's status, such as "Silksong:
Greymoor", on Linux. Silksong tells Steam nothing about where you are, so a small mod writes the
area to a file, and a script starts a Steam entry with that name, which ends when you leave the
area. In the main menu the status is the game's own again. [installing.md](installing.md) says how
to set it up and how to remove it.

```text
/home/you/.local/bin/silksong-area-status play %command%
```

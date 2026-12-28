# resource-tray

A tray icon for KDE Plasma that shows what the PC is busiest with, such as
`CPU 42%`, on a tile that is green, orange from 70% and red from 90%. Its
tooltip names the processes that use the most CPU, memory, GPU, disk and
network, so you can tell what to stop when the PC is slow. A click opens
Plasma's System Monitor, which can quit them.

```text
Busiest: CPU 42%
CPU 42%: yarn-3 15%, plutonium-bootstrap... 7%, kwin_wayland 4%
RAM 59%: gpu-screen-recorder 24%, firefox 5%, claude-desktop 3%
GPU 27%: plutonium-bootstrap... 18%, gpu-screen-recorder 7%, kwin_wayland 7%
Disk 10%, 60 MiB/s: yarn-3 106, plasmashell 1.0
Network 0%, 0.0 MiB/s
```

[installing.md](installing.md) says what it needs, how it counts and how to
remove it.

# resource-tray

A tray icon for KDE Plasma that comes up when the PC is busy and shows with
what, such as `CPU 92%`, on a tile that is orange from 70% and red from 90%.
Its tooltip names the processes that use the most CPU, memory, GPU, disk and
network, so you can tell what to stop when the PC is slow. A click opens
Plasma's System Monitor, which can quit them. While nothing is busy there is no
icon, not even behind the tray's arrow.

```text
Nothing is busy
CPU 29%
plutonium-bootstrapp... 9%, kwin_wayland 3%
RAM 48%
gpu-screen-recorder 24%, plutonium-bootstrapp... 7%
GPU 25%
gpu-screen-recorder 18%, plutonium-bootstrapp... 4%
Disk 13%, 14 MiB/s: gpu-screen-recorder 0.6
Network 0%, 0.0 MiB/s
```

[installing.md](installing.md) says what it needs, how it counts and how to
remove it.

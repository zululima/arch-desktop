# resource-tray

A tray icon for KDE Plasma whose tooltip names the processes that use the most
CPU, memory, GPU, disk and network, so you can tell what to stop when the PC is
slow. A click opens Plasma's System Monitor, which can quit them.

```text
CPU 24%, memory 45%, GPU 45%
CPU: chrome 10%, syncthing 2%, steamwebhelper 2%
Memory: gpu-screen-recorder 5.9 GiB, chrome 1.3 GiB, firefox 1.3 GiB
GPU: kwin_wayland 10%, Xwayland 4%, chrome 3%
Disk 12 MiB/s: chrome 11, syncthing 6.9, claude 0.8
Network 1.3 MiB/s: chrome 0.7
```

[installing.md](installing.md) says what it needs, how it counts and how to
remove it.

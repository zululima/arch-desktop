# rustdesk-start-hidden

Keeps RustDesk in the tray on a KDE Plasma desktop that it hosts. On Wayland, RustDesk 1.5.5 takes
a remote session's mouse and keyboard only when it runs with no argument [1]. Started that way it
always shows its main window [2], and closing that window stops hosting [3]. A KWin script starts
the window minimized and off the taskbar, Alt+Tab and the pager, and a systemd user unit starts
RustDesk at login and again 5 s after it quits, so only the tray icon shows.

- The tray's Open starts a second RustDesk with its own window, since it cannot reach the hidden
  one over D-Bus from inside the Flatpak [4]. Closing that window ends only that copy.
- Quit in the tray menu restarts hosting 5 s later, and `systemctl --user stop
  rustdesk-server.service` stops it.

[installing.md](installing.md) has what it puts where and how each part comes out again.

1. [https://github.com/rustdesk/rustdesk/blob/1.5.5/src/server/input_service.rs#L2561-L2569](https://github.com/rustdesk/rustdesk/blob/1.5.5/src/server/input_service.rs#L2561-L2569)
2. [https://github.com/rustdesk/rustdesk/blob/1.5.5/flutter/lib/main.dart#L155-L167](https://github.com/rustdesk/rustdesk/blob/1.5.5/flutter/lib/main.dart#L155-L167)
3. [https://github.com/rustdesk/rustdesk/blob/1.5.5/flutter/lib/common.dart#L2868-L2888](https://github.com/rustdesk/rustdesk/blob/1.5.5/flutter/lib/common.dart#L2868-L2888)
4. [https://github.com/rustdesk/rustdesk/blob/1.5.5/src/tray.rs#L104-L130](https://github.com/rustdesk/rustdesk/blob/1.5.5/src/tray.rs#L104-L130)

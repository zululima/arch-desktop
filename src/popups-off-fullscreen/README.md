# popups-off-fullscreen

Shows Plasma's notification popups on another screen while a window is fullscreen on theirs. Plasma
6.8.4 shows every popup on the screen of the one panel its own scoring picks [1], and its settings
offer six corners and edges but no screen [2]. This KWin script moves the popups to the nearest free
screen on the left, or on the right when none on the left is free, and back once the fullscreen
window closes.

- By default Plasma shows no popups but critical ones while a fullscreen window has the focus [3].
  The script needs that setting off, as [installing.md](installing.md) says.
- The popups also go back while another window on their own screen has the focus. They stay there
  when no other screen is free, such as when each one is fullscreen or blacked out by an overlay.
- Only Plasma's popups move, not what a game or its overlay draws itself.
- With nine popups up at once, the top one can cover part of the next on a screen that is less tall.

[installing.md](installing.md) has what it puts where and how each part comes out again.

1. [https://github.com/KDE/plasma-workspace/blob/v6.8.4/applets/notifications/global/Globals.qml#L210-L272](https://github.com/KDE/plasma-workspace/blob/v6.8.4/applets/notifications/global/Globals.qml#L210-L272)
2. [https://github.com/KDE/plasma-workspace/blob/v6.8.4/libnotificationmanager/kcfg/notificationsettings.kcfg#L18-L29](https://github.com/KDE/plasma-workspace/blob/v6.8.4/libnotificationmanager/kcfg/notificationsettings.kcfg#L18-L29)
3. [https://github.com/KDE/plasma-workspace/blob/v6.8.4/libnotificationmanager/kcfg/donotdisturbsettings.kcfg#L21-L23](https://github.com/KDE/plasma-workspace/blob/v6.8.4/libnotificationmanager/kcfg/donotdisturbsettings.kcfg#L21-L23)

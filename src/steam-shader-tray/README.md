# steam-shader-tray

A tray icon for Linux that shows whether Steam still has Vulkan shaders to
process, so you can tell before pressing Play whether Steam will make you wait
on its "Processing Vulkan shaders" dialog. Steam holds its passes while a game
runs, so the tray runs them itself then, at idle priority.

| Icon | Shown when |
| --- | --- |
| <img src="icons/steam-shader-tray-busy.svg" width="22" alt="Hourglass"> | Steam or the tray is processing shaders |
| <img src="icons/steam-shader-tray-paused.svg" width="22" alt="Pause"> | A game has shaders left but nothing processes them, or a game on the pause list runs |
| <img src="icons/steam-shader-tray-idle.svg" width="22" alt="Check mark"> | No icon: a notification names the games that finished, and a click opens Steam's library |

Needs Steam installed natively in `~/.local/share/Steam`, Python 3 with
PyGObject and a GdkPixbuf that loads SVG (`python-gobject` and `gdk-pixbuf2` on
Arch Linux), and a StatusNotifierItem tray such as KDE Plasma's. Tested on KDE
Plasma 6.8 on CachyOS. [installing.md](installing.md) says what goes where, and
[how-it-works.md](how-it-works.md) covers the pause list and the processing
during games.

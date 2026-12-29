# rustdesk-one-screen

Makes a KDE Plasma desktop with several screens comfortable to use from a laptop over RustDesk.
While someone is connected, only the main screen stays on, with everything on it 1.75 times as
large. Half a minute after they disconnect, the screens and the windows on them go back to where
they were.

Without it, RustDesk 1.5.5 on Wayland shows all screens side by side in one wide picture, since it
does not ask KDE's desktop portal for them one by one.

It works beside [rustdesk-start-hidden](../rustdesk-start-hidden/README.md), whose service runs
RustDesk. [installing.md](installing.md) says how to install it, change the size and remove it.

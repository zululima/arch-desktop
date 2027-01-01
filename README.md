# arch-desktop

An Arch Linux install USB stick where Claude installs Arch with you, and tools for the desktop it installs.

1. Plug a USB stick of 2 GB or more into a Mac or Linux machine and paste this into Claude Code:
   ```text
   clone https://github.com/zululima/arch-desktop into ~/Projects/arch-desktop, read its src/CLAUDE.md and make me an arch install usb stick
   ```
2. Claude asks your keyboard layout and timezone, then you write the image to the stick or try it in a VM.
3. Boot with Secure Boot off and Ethernet in, sign in to Claude and Chrome, and say "install arch" in Code.
4. Run archinstall in the app's terminal with the config Claude wrote from your wishes.
5. Claude adds your apps and arch-autoupdate, makes the stick exFAT, and you reboot.

`src/scripts/` builds the ISO and writes the stick, and `src/stick/` holds what Claude follows on it. Desktop tools: [rule-checked upgrades](src/arch-autoupdate/README.md), [RustDesk in the tray](src/rustdesk-start-hidden/README.md) and [on one screen](src/rustdesk-one-screen/README.md), [Plasma's stuck dimming undone](src/plasma-undim/README.md), [no popups over fullscreen](src/popups-off-fullscreen/README.md), [Steam's shader work](src/steam-shader-tray/README.md), [what slows the PC](src/resource-tray/README.md), [Steam's friends list at login](src/steam-friends-at-login/README.md), [softer DualSense rumble](src/ds5-rumble-power/README.md), [Spotify moved by its top row](src/spotify-drag/README.md), [a refresh rate per game](src/with-refresh-rate/README.md), [Plutonium games in Steam](src/plutonium-game/README.md), [Silksong's area in Steam's status](src/silksong-area-status/README.md), [Steam screenshots with no overlay](src/steam-screenshot-key/README.md) and [Slippi's free ranked days](src/slippi-ranked-cover/README.md).

Booted in a VM, not yet on a PC ([rough edges](src/docs/design.md)). Code AGPL-3.0-or-later, the rest [CC BY-SA 4.0](LICENSE-PROSE).

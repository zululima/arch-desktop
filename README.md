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

`src/scripts/` builds the ISO, which you write with `write-stick.sh`, and `src/stick/` holds what Claude follows on it. Desktop tools: [arch-autoupdate](src/arch-autoupdate/README.md) upgrades the system when fixed rules call it safe, [rustdesk-start-hidden](src/rustdesk-start-hidden/README.md) keeps RustDesk in the tray, [plasma-undim](src/plasma-undim/README.md) undoes Plasma's stuck screen dimming, [popups-off-fullscreen](src/popups-off-fullscreen/README.md) keeps notifications off a fullscreen screen, [steam-shader-tray](src/steam-shader-tray/README.md) shows when Steam processes shaders, [resource-tray](src/resource-tray/README.md) names what slows the PC, [steam-friends-at-login](src/steam-friends-at-login/README.md) opens Steam's friends list, [ds5-rumble-power](src/ds5-rumble-power/README.md) turns a DualSense's rumble down and [spotify-drag](src/spotify-drag/README.md) moves Spotify by its top row.

Booted in a VM, not yet on a PC ([rough edges](src/docs/design.md)). Code AGPL-3.0-or-later, the rest [CC BY-SA 4.0](LICENSE-PROSE).

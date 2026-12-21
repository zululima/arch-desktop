# How arch-autoupdate works

## How it runs

| When | What |
|---|---|
| 15 min after boot, then every 6 h, or when you type `update` | `arch-autoupdate run` scores the pending list from 0 to 100 |
| Score 70 or more and no hold | downloads the packages and stages them in `/system-update` |
| Score under 70, or a hold | stages nothing and writes the reason |
| Next boot after a stage | systemd's offline-update mode installs exactly the checked packages before the login screen, then reboots |
| Very first stage | a test boot that installs nothing; upgrades stage only after it passes |
| Each check | updates system Flatpaks and installs the NVIDIA GL extension that matches the running driver |
| Each new terminal | prints any hold that waits on you, then, once, what the last install or Flatpak update changed, and names `update claude` when something needs judgment (`src/arch-autoupdate/shell/arch-autoupdate.bash`, sourced by `~/.bashrc`) |
| A check with no repo upgrade pending | builds AUR updates from plain `git clone`s of aur.archlinux.org and stages them for the next boot |

## Commands

| Command | Does |
|---|---|
| `update` | runs the check now, without a password, and prints the result |
| `update claude` | starts Claude Code on the holds, .pacnew files and pacman warnings the updater leaves to you |
| `arch-autoupdate check` | dry run: scores the pending upgrade, changes nothing |
| `arch-autoupdate status` | last check, what is staged, last install |
| `sudo arch-autoupdate ack <id>` | marks a news item as handled after you did what it asks |
| `sudo arch-autoupdate aur-approve <base>` | lets an AUR change you have read build |

## Rules

Holds, each of which stops the upgrade whatever the score: pacman's dry run fails, `pacman.conf`
lacks an architecture that `extra_arch` names (none by default), Arch news, or CachyOS news when
`pacman.conf` lists a CachyOS repo, since the last full upgrade asks for manual intervention, a
program pacman does not upgrade would lose a library it links, low space on `/` or the ESP (EFI
system partition), no snapper with snap-pac.

Points off: kernel, NVIDIA, mesa, glibc, systemd, bootloader, Plasma, Qt, python and pacman updates
by the size of the version jump, shrinking as the build ages; open bug reports against the new
versions that can apply to this machine's hardware and setup; recent news naming a pending package;
a local build that a repo build replaces.

AUR: an update builds on its own only when its PKGBUILD and .SRCINFO change in nothing but the
version and checksums since the commit the installed build came from. Anything else, such as a new
file, dependency, maintainer or build step, waits for you to read the diff the hold names. Builds
run with `makepkg` as the `aurbuild` user, with `/home` hidden.

Weights are at the top of `src/arch-autoupdate/arch-autoupdate`, the threshold in
`/etc/arch-autoupdate.conf`.

Logs are in `/var/log/arch-autoupdate`. To undo an upgrade, boot the snapper snapshot taken before
it from the Limine boot menu.

## Requirements

- Arch Linux with systemd, Python 3, and snapper with snap-pac on the root subvolume.
- Flatpak, for the Flatpak updates, and Claude Code, for `update claude`; both optional.

Runs on Arch Linux with KDE Plasma 6.8 and the linux and linux-lts kernels. Until 2026-12-17 it ran
on CachyOS with the cachyos-v4 kernels, which is where its CachyOS news and kernel issue checks come
from; they run only while `pacman.conf` lists a CachyOS repo.

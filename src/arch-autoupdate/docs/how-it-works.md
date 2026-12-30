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
| Each check | builds AUR updates from plain `git clone`s of aur.archlinux.org and stages them for the next boot; one whose PKGBUILD has a `build()` step waits while a repo upgrade is pending |
| A built AUR package that `aur_now` names | installs at once with `pacman -U`, while the system runs |
| Each boot, once the network is up, with `arch-autoupdate-aur-now.service` enabled | `arch-autoupdate aur-now` installs a newer build of each package `aur_now` names, so an app that starts at login can wait for it and open as its newest build |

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
version, the checksums and the dependency lists since the commit the installed build came from, and
every package those lists newly name is one you have installed and Arch's own repositories (`core`,
`extra` and `multilib`) hold. Anything else, such as a new file, maintainer, build step or source
commit, a dependency you lack or one from the AUR, or a changed dependency list that holds more than
plain or quoted names, waits for you to read the diff the hold names. The commit the installed build
came from is on record once an update built here is installed or you have approved one, so the first
update of a package you installed by hand waits for you too. Builds run with `makepkg` as the
`aurbuild` user, with `/home` hidden.

A package that compiles something, one whose PKGBUILD has a `build()` step, builds only once no
repo upgrade is pending, so it links against the libraries it will run with. A package with no
such step repackages a finished program, such as a vendor's `.deb`, and builds at every check: a
repo upgrade is pending at most checks on a rolling release, so waiting for none would hold such a
package back for days.

A built package installs at the next boot with the staged upgrade. One that `aur_now` in
`/etc/arch-autoupdate.conf` names by its package base installs at once with `pacman -U` instead,
which snap-pac brackets with snapshots like any transaction. A copy of the program that is running
keeps its version until it is started again, and the first new terminal names the install. When
that install fails, the package stays staged for the next boot.

A check runs 15 minutes after boot, by when an app that starts at login has long been open as the
old build. `arch-autoupdate-aur-now.service`, when enabled, closes that gap: once the network is up
at boot it looks for a newer build of each package `aur_now` names, and of no other, and installs
it. It scores and stages nothing, does nothing while an upgrade is staged, and leaves a package
with a `build()` step, and anything that needs you, to the check, which waits while it runs. The
unit stays active once it has run, so a login script can hold an app back until then: it waits
while `systemctl is-active arch-autoupdate-aur-now.service` prints neither `active` nor `failed`,
up to a limit of its own, then starts the app.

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

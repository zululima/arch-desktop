# Installing arch-autoupdate

What arch-autoupdate puts where, what it changes on the system, and how each part comes out
again. A coding agent such as Claude Code can install, update or remove it from this page, in a
clone of arch-desktop, from whose root the paths below are. Everything outside your home folder
needs root. It needs snapper with snap-pac on a btrfs root and `pacman-contrib` for `checkupdates`.

## What goes where

| File | From | What it is |
| --- | --- | --- |
| `/usr/local/bin/arch-autoupdate` | `src/arch-autoupdate/arch-autoupdate`, mode 755 | The updater. |
| `/etc/arch-autoupdate.conf` | `src/arch-autoupdate/arch-autoupdate.conf.in`, mode 644, with `@HOME@` replaced by your home folder, only when the file is missing | Its settings: the score threshold, free space limits, the folders checked for libraries an upgrade removes and the AUR packages that install as soon as they are built. |
| `/etc/systemd/system/arch-autoupdate.service`, `arch-autoupdate.timer`, `arch-autoupdate-install.service` and `arch-autoupdate-aur-now.service` | `src/arch-autoupdate/systemd/`, mode 644 | The check, its timer, the install at boot and the step that installs a newer build of the packages `aur_now` names at each boot. |
| `/etc/systemd/system/system-update.target.wants/arch-autoupdate-install.service` | a link to `../arch-autoupdate-install.service` | Makes systemd's offline-update mode run the install. |
| `/etc/polkit-1/rules.d/50-arch-autoupdate.rules` | `src/arch-autoupdate/50-arch-autoupdate.rules.in`, mode 644, with `@USER@` replaced by your user name | Lets you start the check without a password, and nothing else. |
| `/etc/sysusers.d/arch-autoupdate.conf` | `src/arch-autoupdate/sysusers.conf`, mode 644 | The `aurbuild` user that AUR packages build as. |
| `/var/lib/arch-autoupdate-build/` | a folder owned by `aurbuild` | Where AUR packages build. |
| `~/.local/bin/update` | a link to `src/arch-autoupdate/update` in the clone | The `update` command. |
| a line in `~/.bashrc` | a line that sources `src/arch-autoupdate/shell/arch-autoupdate.bash` by its full path in the clone, when the file is there | Prints the holds that wait on you and what the last install changed in each new terminal. |
| `/var/lib/arch-autoupdate/` and `/var/log/arch-autoupdate/` | written by the updater | Its state, staged upgrades and logs. |

## What it changes

- Nothing in `/etc/pacman.conf`. Only when you set `extra_arch` in `/etc/arch-autoupdate.conf`,
  such as to `x86_64_v4` for a repository built for it, must the `Architecture` line list it too,
  as in `Architecture = auto x86_64_v4`, since Arch's pacman resolves `auto` to `x86_64` alone.
  Until it does, each check holds the upgrade.
- Once the files are in place, `systemd-sysusers /etc/sysusers.d/arch-autoupdate.conf` adds the
  `aurbuild` user, `systemctl daemon-reload` reads the units, and `systemctl enable --now
  arch-autoupdate.timer` starts the timer. Past the first 15 minutes after boot, enabling it
  starts the first check at once.
- `systemctl enable arch-autoupdate-aur-now.service` is optional, for a machine whose `aur_now`
  names an app that starts at login: each boot then installs a newer build of those packages once
  the network is up, as `src/arch-autoupdate/docs/how-it-works.md` says.

## Checking it

- `arch-autoupdate aur-test`, as root and with the name of an installed AUR package, builds that
  package in the sandbox and keeps nothing.
- `systemctl start --wait arch-autoupdate.service` runs a check, and `arch-autoupdate status`
  prints it.
- `arch-autoupdate check` scores the pending upgrade without root and changes nothing.

## Updating

Put `src/arch-autoupdate/arch-autoupdate` and any changed unit or rule in place again, with the
modes above, and run `systemctl daemon-reload` after a unit changed. `/etc/arch-autoupdate.conf`
stays as it is. `cmp src/arch-autoupdate/arch-autoupdate /usr/local/bin/arch-autoupdate` shows
whether the installed updater is the clone's.

## Removing it

- `systemctl disable --now arch-autoupdate.timer`, and `systemctl disable
  arch-autoupdate-aur-now.service` when it was enabled.
- When `/system-update` is a link to `/var/lib/arch-autoupdate/staged`, delete the link, or the
  next boot installs the staged upgrade.
- Delete the files and folders in the table, the link in `system-update.target.wants` included,
  then run `systemctl daemon-reload`.
- `userdel aurbuild` removes the build user.
- Remove the line from `~/.bashrc`, and delete `~/.cache/arch-autoupdate-seen`.

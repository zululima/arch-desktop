# arch-autoupdate

Paths are from the root of the arch-desktop checkout.

- Dry run, no root: `src/arch-autoupdate/arch-autoupdate check` (reads `/etc/arch-autoupdate.conf`,
  or the file `ARCH_AUTOUPDATE_CONF` names).
- Check after an edit: `python3 -m unittest discover -s src/arch-autoupdate/tests`, `bash -n
  src/arch-autoupdate/update` and `bash -n src/arch-autoupdate/shell/arch-autoupdate.bash`, one file
  per `bash -n`, since it parses only the first it is given.
  `src/arch-autoupdate/githooks/pre-commit` runs all three before each commit, with `core.hooksPath`
  set to `src/arch-autoupdate/githooks` in the checkout. A change to a rule comes with a test that
  fails without it.
- The installed copy is `/usr/local/bin/arch-autoupdate`, root-owned, so a change reaches the timer
  only through the root steps that Updating in `src/arch-autoupdate/installing.md` gives, which the
  cachyos skill's sudo run rules cover. A change to `src/arch-autoupdate/arch-autoupdate` goes into
  that turn's sudo script, and no reply calls it live before `cmp
  src/arch-autoupdate/arch-autoupdate /usr/local/bin/arch-autoupdate` passes: on 2026-12-06 the bash
  summaries were committed but never installed, so the boot of 2026-12-07 installed 407 packages and
  no terminal listed them.
- `install` runs only in systemd's offline-update mode at boot; never run it by hand on a running
  system.

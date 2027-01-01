# arch-desktop

Builds an Arch Linux install USB stick that opens the Claude desktop app and Chrome on boot, and
holds tools for the desktop it installs. This file is what Claude runs on the machine that builds
the stick. `src/stick/CLAUDE.md` is what Claude follows on the stick. `src/arch-autoupdate/` is the
updater the stick offers for the installed system, and `src/arch-autoupdate/CLAUDE.md` is what
Claude runs when working on it. `src/rustdesk-start-hidden/`, `src/plasma-undim/`,
`src/popups-off-fullscreen/`, `src/steam-shader-tray/`, `src/resource-tray/`,
`src/steam-friends-at-login/`, `src/ds5-rumble-power/`, `src/spotify-drag/`,
`src/with-refresh-rate/`, `src/plutonium-game/`, `src/silksong-area-status/`,
`src/steam-screenshot-key/`, `src/slippi-ranked-cover/` and `src/rustdesk-one-screen/` are desktop
tools, each installed as its `installing.md` says. The stick keeps ai-arch, the repository's name
until 2026-12-19, in its command, files and folders, such as `ai-arch`, `/etc/ai-arch.conf` and
`~/.cache/ai-arch-vm`.

## Build a stick

1. Run `src/scripts/host-info.sh`, which prints this machine's keyboard layouts, timezone and SSH
   public keys, and `src/scripts/build-iso.sh --check-tools`. When a build tool is missing, it
   prints the install command, which needs sudo: ask before the person runs it in their own
   terminal.
2. Ask which keyboard layout the stick should use, recommending the one `host-info.sh` found,
   then ask whether the timezone it detected is right. Turn the layout into two names: a Linux
   console keymap, such as `fi`, `us`, `uk`, `de-latin1` or `sv-latin1`, and an XKB layout for
   the desktop app and the installed desktop, such as `fi`, `us`, `gb`, `de` or `eu` for EurKEY.
   A layout the console has no keymap for, such as EurKEY, takes the keymap of the layout it
   builds on: `us` for EurKEY.
3. Say that the ISO is about 1.6 GB before the first download, and ask first on a metered or
   mobile connection.
4. Run `src/scripts/build-iso.sh --keymap <keymap> --xkb-layout <layout> --timezone <zone>`, with an
   option below only when the person asks for what it gives.
5. Give the person the write step, which they run in their own terminal because it needs sudo
   and erases a disk: `<repo>/scripts/write-stick.sh <iso>`. Never run it yourself, and never run
   `dd` or anything else that writes to a disk.
6. Tell them how it goes on the stick. They boot it with the firmware's boot menu key (often
   F11, F12 or F8) and Secure Boot off, since the official ISO does not support it, with a network
   cable in. The stick installs the Claude desktop app and Google Chrome, a few minutes, and opens
   them side by side. They sign in by email or with Google in the app and on the Claude sign-in
   tab that the Claude in Chrome extension opens, open the app's Code tab and say "install arch".
   Without a network at boot, they connect on the console, with `iwctl` for Wi-Fi, and type
   `ai-arch`.

## Try it in a VM

When the person wants to try the stick in a virtual machine, build the ISO as in steps 1 to 4 and,
in place of step 5, run `src/scripts/test-vm.sh <iso>` in the background. It boots the ISO the way a
PC boots the stick, with UEFI, Secure Boot off, a network and a blank 40 GB disk, and the person
goes on in its window from step 6. On a Linux PC with KVM it runs at close to full speed; without
KVM, as on a Mac with Apple silicon, QEMU emulates the PC and everything takes many times longer.
When QEMU or its UEFI firmware is missing, the script prints the install command: ask before the
person runs it in their own terminal. `src/scripts/test-vm.sh --screenshot` saves the VM's screen as
a PNG and prints its path, for you to look at. After the install, `src/scripts/test-vm.sh` with no
ISO boots the installed disk, which stays in `~/.cache/ai-arch-vm` until the person deletes it.

## Options

- `--token-file ~/.config/ai-arch/token` logs Claude Code in on the console, the fallback when the
  app fails, where a login link cannot be copied. The person runs
  `<repo>/scripts/save-token.sh` in their own terminal: it runs `claude setup-token`, asks for
  the token without showing it, and offers a passphrase, which the stick asks for before Claude
  uses the token. You never run it, and never read, print or copy the token file. Without a
  passphrase, whoever holds the stick before its first boot holds a token to the person's Claude
  plan, valid for a year; on first boot the stick moves it into RAM and erases it from itself,
  `write-stick.sh` deletes the ISO that holds it, and Claude on the stick has the person revoke
  it.
- `--github-keys <user>` or `--ssh-key <file>` let another device log in to the stick over SSH:
  the first allows every key the GitHub user registered (`gh api user --jq .login`), the second
  one key. A key that exists only in the SSH agent goes to a file with
  `ssh-add -L | sed -n <n>p > <scratch>/key.pub`.

## Rules

- Ask one question at a time, with a recommended answer.
- Only macOS and Linux hosts are supported.

## Check a change

- `bash -n` and `shellcheck` on every changed script.
- `node --check` on `package/contents/code/main.js` of `src/rustdesk-start-hidden/` or
  `src/popups-off-fullscreen/`, and on Plasma the check in that tool's `installing.md`. KWin 6.8.4
  stops on an object spread, such as `{ ...a }`, that `node --check` lets through.
- A change to how `src/with-refresh-rate/with-refresh-rate` ends is tried with several end signals a
  millisecond apart: with an `exit` in the signal trap, a second signal skips the switch back.
- A change to `src/plutonium-game/plutonium-game` is tried until the game's own menu shows or its own
  log fills: a Black Ops II that hangs at its console window keeps its process.
- A change to `src/plutonium-game/plutonium-map-status` is tried on a stand-in log that names a map
  and then the menu, `frontend` in Black Ops and `ui_zm` in Black Ops II, with a stand-in `steam` on
  the `PATH`, since the real one shows the map to the person's friends.
- A change to `src/silksong-area-status/` is tried on a stand-in game and a stand-in `steam` on the
  `PATH`, then on the real game on a hidden desktop, with a `HOME` of its own that holds a copy of
  the saves. Started with window-size options, Silksong looks for its settings in another folder and
  stops at its language screen.
- A change under `src/arch-autoupdate/` gets the checks `src/arch-autoupdate/CLAUDE.md` names, which
  `git config core.hooksPath src/arch-autoupdate/githooks` runs before each commit.
- `cargo build --locked --manifest-path src/plasma-undim/Cargo.toml`, and the same with the
  `Cargo.toml` of `src/ds5-rumble-power/`, `src/spotify-drag/` or `src/steam-screenshot-key/`, on a
  change to one of them. spotify-drag's sizes and offsets come from the bindings in the
  `cef-dll-sys` crate of the CEF version Spotify ships. `cargo test --locked --manifest-path
  src/resource-tray/Cargo.toml` on a change to resource-tray, whose tooltip Plasma cuts off after
  eight lines.
- `cargo test --locked --manifest-path src/slippi-ranked-cover/Cargo.toml` on a change to
  slippi-ranked-cover, then a run with `HOME` set to a folder that holds copies of `shortcuts.vdf`
  and the covers, since a run with the real one draws on the covers Steam shows.
- `cargo test --locked --manifest-path src/rustdesk-one-screen/Cargo.toml` on a change to
  rustdesk-one-screen, then a run beside a stand-in for RustDesk in `dbus-run-session` with an
  `XDG_RUNTIME_DIR` and `HOME` of its own, where `kwin_wayland --virtual --output-count 3` gives
  three screens that no one sees. The log lines the stand-in writes are in the tests of
  `rustdesk.rs`.
- `python3 -I -c 'import ast, sys; ast.parse(open(sys.argv[1]).read())'
  src/steam-shader-tray/steam-shader-tray` on a change to the tray, whose reading of Steam's
  `logs/shader_log.txt` is tested through `Tray.feed` with the log's raw bytes, since each of its
  lines ends in CR LF.
- `src/scripts/build-iso.sh --keymap us --xkb-layout us --timezone UTC --cidata-only --out
  <scratch>` builds only the CIDATA image and `user-data`; check `user-data` with `cloud-init schema
  --config-file`.

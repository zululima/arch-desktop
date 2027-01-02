# Installing spotify-drag

spotify-drag is one Rust library that Spotify loads when it starts: `src/spotify-drag/lib.rs`, and
`buttons.js` beside it, which the library runs in Spotify's page. It changes none of Spotify's own
files.

## What it needs

- Spotify from Flathub, `com.spotify.Client`. It has been tried with 1.2.95.453 on Plasma 6.8.4 on
  Wayland, and not on X11 or another desktop.
- Rust and cargo to build it, such as Arch's `rust` package.

## Where it goes

The library goes in `~/.var/app/com.spotify.Client/data/spotify-drag.so`, a folder Spotify's
sandbox can read, and a Flatpak override for your user sets `LD_PRELOAD` to it. Run from the root of
a clone of arch-desktop, and again after a `git pull`:

```bash
cargo build --release --locked --manifest-path src/spotify-drag/Cargo.toml && \
  install -D src/spotify-drag/target/release/libspotify_drag.so \
    ~/.var/app/com.spotify.Client/data/spotify-drag.so && \
  flatpak override --user com.spotify.Client \
    --env=LD_PRELOAD="$HOME/.var/app/com.spotify.Client/data/spotify-drag.so"
```

Then quit Spotify and start it again.

## Taking the title bar away

Plasma draws its title bar above Spotify until a KWin window rule takes it away. This adds the rule
to `~/.config/kwinrulesrc` beside any others, and works at once:

```bash
for key in "Description=Spotify without a title bar" wmclass=com.spotify.Client \
  wmclassmatch=1 types=1 noborder=true noborderrule=2; do
  kwriteconfig6 --file kwinrulesrc --group spotify-no-title-bar \
    --key "${key%%=*}" "${key#*=}"
done && \
  busctl --user call org.kde.KWin /KWin org.kde.KWin reconfigure
```

## What it changes

- An empty part of the top row moves the window, and a double click there maximises it or restores
  its size. The row's buttons, its search field and the three-dot menu work as before.
- The window's edges resize it.
- Spotify draws no minimise, maximise or close button on Linux, so the library adds them at the right
  end of the row, which makes room for them as Spotify's row does on Windows. They are hidden in
  full screen. Close does what closing the window does without spotify-drag.

## After a Spotify update

It reads CEF's structures at the places CEF 146 has them, and leaves alone one whose size differs.
A Spotify with a newer CEF can therefore run without some or all of this until the sizes and offsets
in `lib.rs` are updated, and it names each such structure on its standard error output. Without the
buttons, Alt+F3 on Plasma opens a menu that has all three.

The buttons look for the row by its id, `global-nav-bar`. A Spotify that renames it still shows them,
but lays them over whatever stands at the right end of its row.

When Spotify crashes within 10 seconds of two starts in a row, the next starts run without
spotify-drag until Spotify's CEF version changes. `spotify-drag-starts`, beside the library, counts
them, and deleting that file turns spotify-drag on again.

## Removing it

The first command leaves any other override you set for Spotify as it is, and the second takes the
window rule away:

```bash
flatpak override --user --unset-env=LD_PRELOAD com.spotify.Client && \
  rm ~/.var/app/com.spotify.Client/data/spotify-drag.so
```

```bash
sed -i '/^\[spotify-no-title-bar\]$/,/^$/d' ~/.config/kwinrulesrc && \
  busctl --user call org.kde.KWin /KWin org.kde.KWin reconfigure
```

Then quit Spotify and start it again, which brings the title bar back.

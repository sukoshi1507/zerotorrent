# ZeroTorrent

A lightweight BitTorrent client for the M5Stack CardputerZero, in Rust, on the [librqbit](https://github.com/ikatson/rqbit)
engine. Its screens are laid out with ratatui and drawn on the 320x170 framebuffer; everything is done from the
built-in keyboard.

![list](screenshot/list-fr.png)

- **Add**: `a` to type a magnet link, or drop a `.torrent` file in `~/Downloads/torrents/watch` (it is renamed
  `.torrent.added` once taken).
- **Keys**: `↑ ↓` choose, `Enter` detail, `p` pause or resume, `d` remove (files kept or erased), `s` settings,
  `h` help, `F2` language, `q` quit.
- **Screen off**: transfers go on with the screen off or behind another app (`X-Gh0st-Background`); the screen is
  kept on only while the help plays.
- **Settings** (`~/.config/zerotorrent/zerotorrent.toml`): download folder (default `~/Downloads/torrents`),
  download and upload limits (applied at once), peers per torrent, port, UPnP, language.
- **Seeding** goes on after 100 % by default.
- French, English, Japanese and Simplified Chinese.

Log: `~/.local/share/zerotorrent/zerotorrent.log`. Resume data: `~/.local/share/zerotorrent/session`.

## Build

```sh
cargo test
cargo run -p zerotorrent-app -- --png out.png --scene list --lang en   # a capture, no device needed
packaging/build-deb.sh                                                 # dist/ZeroTorrent_<version>_rev1_arm64.deb
```

The package needs the `aarch64-unknown-linux-musl` Rust target, `zig` and `cargo-zigbuild`. Install on the device
with `sudo apt install ./ZeroTorrent_*.deb`; ZeroTorrent then appears in the launcher.

Plan and progress (French): [PLAN.md](PLAN.md). Third parties: [THIRD_PARTY.md](THIRD_PARTY.md). Licence: MIT.

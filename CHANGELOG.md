# Changelog

## 0.1.0 rev3 - 2026-12-25

- A magnet link sent as a text message with LocalSend is asked on screen and added (tried on the device).
- The LocalSend question is a demo scene in the middle of the screen (starfield, copper bars, wavy title, time
  left to answer); the screen stays on while it is asked.
- LocalSend messages are kept up to 8192 characters (magnet links with many trackers).
- `zerotorrent-send` example `send`: sends files or a magnet link to a device by its address.

## 0.1.0 - 2026-12-24

- First version: a lightweight BitTorrent client for the CardputerZero on the librqbit engine, with a ratatui layout
  drawn on the framebuffer.
- Add torrents by typing a magnet link, by dropping a `.torrent` in `~/Downloads/torrents/watch`, with LocalSend
  from a phone (asked on screen, `.torrent` files only), or from the phone page (off by default, 6-digit code).
- Transfers go on with the screen off or behind another app (`X-Gh0st-Background`); seeding goes on after 100 %.
- List, detail, settings (folder, live speed limits, peers, port, UPnP, LocalSend, phone page).
- Help as a demo: the CardputerZero in 3D, the swarm, the screen going dark, with a chiptune.
- Arrows without Fn: `f` `x` `z` `c`, wherever nothing is being typed.
- French, English, Japanese, Simplified Chinese (F2).
- Seen on the device: 2.8 MB/s, 16 MB of memory, download going on with the screen off, closing in 1 s.
  LocalSend and the phone page were then tried from a phone: both work.

# Third parties

## Libraries and fonts

- [librqbit](https://github.com/ikatson/rqbit) (Apache-2.0): the BitTorrent engine, with its dependencies (tokio,
  rustls with aws-lc-rs, and others: MIT, Apache-2.0, ISC, BSD).
- [ratatui](https://github.com/ratatui/ratatui) (MIT): layout and widgets only, no terminal.
- [zerostack-cardputer3d](https://github.com/sukoshi1507/zerostack-cardputer3d) (MIT): the 3D CardputerZero, demo
  effects and chiptune of the help.
- ab_glyph, memmap2, png, serde, toml, unicode-width, libc (MIT or Apache-2.0).
- Noto Sans CJK from the system (`fonts-noto-cjk`, SIL OFL 1.1), not shipped.

`crates/zerotorrent-send` (LocalSend v2) is copied from zerocart-send, code from ZeroCart that its author
relicensed MIT for ZeroTorrent; it uses aws-lc-rs instead of ring here. It was written from the open protocol
(https://github.com/localsend/protocol) and from [ZeroSend](https://github.com/InstantComet/zerosend) (MIT). Its
dependencies: rustls, rcgen, sha2, socket2, getrandom, serde_json (MIT, Apache-2.0 or ISC).

`crates/zerostack-platform` (canvas, framebuffer, Gh0st OS link, keyboard, screenshots) is copied unchanged from
the family project ZeroAIComposer (MIT, same author).

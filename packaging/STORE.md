# Store submission (CardputerZero Store)

Prepared 2026-12-25 for the first submission of ZeroTorrent 0.1.0 (package revision 3). The first version is read by
a person and needs a short video of the app on the device; later updates are merged on their own.

## Ready

| Piece | Where | State |
|---|---|---|
| Package | `dist/ZeroTorrent_0.1.0_rev3_arm64.deb` (also in the GitHub release `v0.1.0-rev3`) | built, installed and tried on the device |
| Store texts, permissions, locales, `share_code` ZTOR | `app-builder.json` | done (en; summaries in fr, ja, zh-CN) |
| Icon (260 px) | `packaging/icon.png` (from `tools/make_icon.py`) | done |
| Screenshots | `screenshot/list-en.png`, `incoming-en.png`, `detail-en.png`, `help-title-en.png`, `help-swarm-en.png` | regenerated from the code (`zerotorrent --png … --scene …`) |
| Versions agree | `packaging/check-version.sh` (Cargo.toml, app-builder.json, CHANGELOG.md) | 0.1.0 |
| Licences, advisories, sources | `cargo deny check` (`deny.toml`) | ok; one advisory ignored with its reason |
| Install policy | every shared path starts with `zerotorrent`; no `postinst`, no user service | checked by hand (the policy script of `CardputerZero/packages` is not on this machine) |
| Permissions | network, background_service (`X-Gh0st-Permissions=network`, `X-Gh0st-Background=true`) | match the `.desktop` |

## Publish (owner's decision)

From the root of this repository, on the machine that has `~/AppBuilder/czdev`:

```sh
GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=url.https://github.com/.insteadOf GIT_CONFIG_VALUE_0=git@github.com: \
  ~/AppBuilder/czdev publish --deb dist/ZeroTorrent_0.1.0_rev3_arm64.deb
```

The `.deb` is not in git (`dist/` is ignored): take it from the release `v0.1.0-rev3` or rebuild it with
`packaging/build-deb.sh --revision rev3`.

## The video (1 to 2 minutes, on the device)

1. Launch ZeroTorrent from the launcher: the list (or the empty screen saying how to add).
2. Add a free torrent (e.g. the Debian netinst `.torrent`) by sharing it from the phone with LocalSend: the demo
   question in the middle of the screen, `1` to accept, the torrent appears and starts.
3. Share a magnet link as text from the phone: asked, accepted, added.
4. Move in the list and the settings with `f` `x` `z` `c` (no Fn); show the detail (`Enter`).
5. Turn the screen off for a few seconds, back on: the progress has moved.
6. `h`: the help demo with its music (a scene or two, `←→`).
7. The phone page in the phone's browser, with the code (blur or hide the address if you prefer).
8. `q`: closes at once.

A phone video carries the GPS position: publish a copy without metadata, never the original.

```sh
ffmpeg -i IMG_xxxx.MOV -map_metadata -1 -c copy zerotorrent-demo.mp4
```

## Open question

Whether the Store accepts a BitTorrent client is not known. The description says it is meant for free and legal
content (Linux images, Creative Commons films), seeding can be limited or paused, and nothing is downloaded without
the person adding it.

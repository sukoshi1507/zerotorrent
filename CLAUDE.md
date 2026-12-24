# ZeroTorrent - working notes (created 2026-12-24)

Lightweight BitTorrent client for the CardputerZero (librqbit engine). Plan and decisions: PLAN.md (French).
Platform rules: ../AUDIT-PLATEFORME-2026-12-09.md then ../NOTES-2026-12-19.md.

- Device target `aarch64-unknown-linux-musl`, static (tests run on the host). librqbit's `rust-tls` pulls
  aws-lc-sys (C): build the C with zig (`cargo zigbuild --release --target aarch64-unknown-linux-musl`); plain
  `aarch64-linux-gnu-gcc` uses glibc headers and the link fails on `__isoc23_*`.
- UI: ratatui layout only (no crossterm, no terminal), drawn on the family canvas; keyboard via evdev.
- Common files (canvas, fb, gh0st, input, screenshot): copy unchanged from
  ../ZeroAIComposer/crates/zerostack-platform. Do not copy gh0st.rs from zerocart (it diverges).
- Background downloads with the screen off: follow zerokiwix (shell link, X-Gh0st-Background=true).
- Never put the device address in committed files. Publish/tag/push only on the owner's explicit decision.
- Checks: `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`,
  `cargo test`. Captures: `zerotorrent --png out.png --scene list|empty|add|delete|help|detail|settings --lang fr|en|ja|zh` (deterministic),
  `--at <s>` with help. Help = demo in ui/demo.rs (cardputer3d effects + chiptune Track::Demo, 5 scenes on its bars);
  draw time: `cargo run --release -p zerotorrent-ui --example help_bench [lang]`.
- grid.rs: ratatui cells (53x14, 6x12 px) painted with Noto; box/block chars drawn as shapes; `grid::RIGHT` (RAPID_BLINK)
  right-aligns a run. Windows are full width on purpose.
- Network test without screen: `cargo run --release -p zerotorrent-core --example fetch -- <file.torrent|magnet> <secs> <dir>`.
- Device build: `cargo zigbuild --release --target aarch64-unknown-linux-musl -p zerotorrent-app` (8.6 MB static).
- Where we are: PLAN.md section 8 ("Avancement"), last paragraph = next step.

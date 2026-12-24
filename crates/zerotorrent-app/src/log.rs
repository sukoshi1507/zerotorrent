// SPDX-License-Identifier: MIT
//! The log, `~/.local/share/zerotorrent/zerotorrent.log`, emptied at each start. Gh0st OS keeps the app's stderr and
//! nothing of it can be read over ssh, so the file is the only way to know what happened on the device.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

static LOG: Mutex<Option<(File, Instant)>> = Mutex::new(None);

/// Opens (and empties) the log in `dir`; without it, lines only go to stderr.
pub fn open(dir: &Path) {
    let file = std::fs::create_dir_all(dir).and_then(|()| File::create(dir.join("zerotorrent.log")));
    match file {
        Ok(f) => *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some((f, Instant::now())),
        Err(e) => eprintln!("zerotorrent: no log in {}: {e}", dir.display()),
    }
}

/// One line, with the seconds since the start.
pub fn line(msg: &str) {
    eprintln!("zerotorrent: {msg}");
    if let Some((f, start)) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "[{:9.3}] {msg}", start.elapsed().as_secs_f64());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_go_to_a_fresh_file() {
        let d = std::env::temp_dir().join(format!("zerotorrent-log-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("zerotorrent.log"), "old run\n").unwrap();
        open(&d);
        line("hello");
        let text = std::fs::read_to_string(d.join("zerotorrent.log")).unwrap();
        assert!(!text.contains("old run") && text.contains("] hello"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
    }
}

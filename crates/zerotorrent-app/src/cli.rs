// SPDX-License-Identifier: MIT
//! The command line. APPLaunch gives no argument; the others are for captures, and a mistyped one is said rather than
//! taken for a plain launch.

use std::path::PathBuf;
use zerotorrent_ui::Lang;

pub const USAGE: &str = "\
usage: zerotorrent [OPTIONS]

Without an option the app runs on the CardputerZero's screen.

  --png OUT.png      draw one screen of the demo list into a file and leave (no screen, no keyboard)
    --scene NAME     list, empty, add, delete, help, detail, settings, incoming or web
    --at SECONDS     with the help: this far into its demo (default 2)
  --lang CODE        fr, en, ja or zh
  -h, --help         this text
  -V, --version      the version
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scene {
    #[default]
    List,
    Empty,
    Add,
    Delete,
    Help,
    Detail,
    Settings,
    Incoming,
    Web,
}

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub png: Option<PathBuf>,
    pub scene: Scene,
    pub lang: Option<Lang>,
    /// Seconds into the help's demo.
    pub at: Option<f32>,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Run(Options),
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut o = Options::default();
    let mut scene = false;
    while let Some(name) = args.next() {
        let mut value = || args.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("{name} needs a value"));
        match name.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--png" => o.png = Some(PathBuf::from(value()?)),
            "--scene" => {
                let v = value()?;
                o.scene = match v.as_str() {
                    "list" => Scene::List,
                    "empty" => Scene::Empty,
                    "add" => Scene::Add,
                    "delete" => Scene::Delete,
                    "help" => Scene::Help,
                    "detail" => Scene::Detail,
                    "settings" => Scene::Settings,
                    "incoming" => Scene::Incoming,
                    "web" => Scene::Web,
                    _ => return Err(format!("--scene: {v:?} is not list, empty, add, delete, help, detail, settings, incoming or web")),
                };
                scene = true;
            }
            "--at" => {
                let v = value()?;
                o.at = Some(
                    v.parse()
                        .ok()
                        .filter(|s: &f32| s.is_finite() && *s >= 0.0)
                        .ok_or_else(|| format!("--at: {v:?} is not a number of seconds"))?,
                );
            }
            "--lang" => {
                let v = value()?;
                if !["fr", "en", "ja", "zh"].contains(&v.as_str()) {
                    return Err(format!("--lang: {v:?} is not fr, en, ja or zh"));
                }
                o.lang = Some(Lang::from_code(&v));
            }
            other => return Err(format!("unknown option {other:?}")),
        }
    }
    if scene && o.png.is_none() {
        return Err("--scene only goes with --png".into());
    }
    if o.at.is_some() && o.scene != Scene::Help {
        return Err("--at only goes with --scene help".into());
    }
    Ok(Command::Run(o))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn plain_launch_and_captures() {
        assert_eq!(p(&[]), Ok(Command::Run(Options::default())));
        let Ok(Command::Run(o)) = p(&["--png", "x.png", "--scene", "add", "--lang", "ja"]) else { panic!() };
        assert_eq!((o.png, o.scene, o.lang), (Some("x.png".into()), Scene::Add, Some(Lang::Ja)));
        assert_eq!(p(&["-V"]), Ok(Command::Version));
        let Ok(Command::Run(o)) = p(&["--png", "x.png", "--scene", "help", "--at", "20.5"]) else { panic!() };
        assert_eq!(o.at, Some(20.5));
    }

    #[test]
    fn mistakes_are_said() {
        assert!(p(&["--scene", "add"]).is_err());
        assert!(p(&["--png"]).is_err());
        assert!(p(&["--lang", "de"]).is_err());
        assert!(p(&["--demo"]).is_err());
        assert!(p(&["--png", "x.png", "--at", "3"]).is_err());
        assert!(p(&["--png", "x.png", "--scene", "help", "--at", "soon"]).is_err());
    }
}

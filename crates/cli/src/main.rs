//! klang-cli, klang on the command line: for trying the engine before a mode has a face.
//!
//! ```text
//! klang-cli devices             outputs and their channels
//! klang-cli check               do Navidrome and AudioMuse-AI answer?
//! klang-cli settings            write the settings file with defaults, if there is none
//! klang-cli play <search>       play the first hit, then songs that sound like it
//! klang-cli describe <text>     play what AudioMuse-AI finds for a description
//! klang-cli path <from> <to>    walk from one song to another in eight steps
//! klang-cli mix <file a> <file b>  smart mix of two local files, no server
//! ```
//! While playing: Enter shows the status, `p` pause, `r` resume, `n` next, `b` back, `q` quit.

// A command line tool talks on stdout.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use klang_player::connect::Check;
use klang_player::{
    Event, KeyStore, Muse, Pause, Player, Radio, Settings, SettingsCell, Shuffle, Silence, Start,
};

/// Seconds of B heard after a local mix.
const MIX_AFTER_S: f64 = 20.0;
const PATH_STEPS: usize = 8;
const DESCRIBE_COUNT: usize = 20;
/// How long the player has to say that an output is open.
const OUTPUT_WAIT: Duration = Duration::from_secs(3);
/// How long the loop waits for an event before it looks at the keys.
const EVENT_WAIT: Duration = Duration::from_millis(100);

fn main() -> ExitCode {
    klang_player::logging::start();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        println!("{}", USAGE);
        return ExitCode::FAILURE;
    };

    let result = match (command.as_str(), &args[1..]) {
        ("devices", []) => devices(),
        ("settings", []) => write_settings(),
        ("check", []) => check(),
        ("play", words) if !words.is_empty() => play(&words.join(" ")),
        ("describe", words) if !words.is_empty() => describe(&words.join(" ")),
        ("path", [from, to]) => path(from, to),
        ("mix", [a, b]) => mix(Path::new(a), Path::new(b)),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage: klang-cli devices | check | settings | play <search> | describe <text> | path <from> <to> | mix <file a> <file b>";

/// The player's log of this tool, in the cache: what is tried out here does not count as
/// listened to. The player always keeps one.
fn history_file() -> PathBuf {
    klang_player::cache_dir().join("cli-history.yaml")
}

fn settings() -> Result<Settings, String> {
    Settings::load(&klang_player::settings_path(), KeyStore::System)
}

fn devices() -> Result<(), String> {
    for device in klang_player::devices() {
        let mark = if device.is_default { "*" } else { " " };
        println!(
            "{mark} {:<40} {} ch  {}",
            device.name, device.channels, device.id
        );
    }
    Ok(())
}

fn write_settings() -> Result<(), String> {
    let path = klang_player::settings_path();
    if path.exists() {
        return Err(format!("{} exists; edit it there", path.display()));
    }
    Settings::default().save(&path, KeyStore::System)?;
    println!("wrote {}", path.display());
    Ok(())
}

/// Nothing here would say that the camera is on, so none is switched on.
fn unwatched(mut settings: Settings) -> Settings {
    settings.head.follow = false;
    settings
}

fn open() -> Result<Player, String> {
    let player = Player::open_in(
        SettingsCell::new(unwatched(settings()?)),
        Muse::Ask,
        klang_player::cache_dir(),
        history_file(),
    )
    .map_err(|e| e.to_string())?;
    let trouble = || match player.events().recv_timeout(EVENT_WAIT) {
        Ok(Event::Trouble(why)) => Some(why),
        _ => None,
    };
    await_output(|| player.status().output.is_some(), trouble, OUTPUT_WAIT)?;
    Ok(player)
}

/// Without a device the player runs silent, to try again later; this program has no later.
/// Waits until an output is `open`, else ends with the first `trouble` told.
fn await_output(
    mut open: impl FnMut() -> bool,
    mut trouble: impl FnMut() -> Option<String>,
    limit: Duration,
) -> Result<(), String> {
    let end = Instant::now() + limit;
    let mut why = None;
    while !open() {
        if Instant::now() >= end {
            return Err(why.unwrap_or_else(|| "no audio output".into()));
        }
        why = why.or_else(&mut trouble);
    }
    Ok(())
}

fn check() -> Result<(), String> {
    let checks = klang_player::connect::check(&settings()?);
    let mut failed = false;
    for (name, check) in [
        ("Navidrome", checks.navidrome),
        ("AudioMuse-AI", checks.audiomuse),
    ] {
        match check {
            Check::Off => println!("{name}: not set"),
            Check::Ok => println!("{name}: answers"),
            Check::Readable { https: None, .. } => {
                println!("{name}: answers, readable in the network (http)")
            }
            Check::Readable {
                https: Some(https), ..
            } => {
                println!("{name}: answers, readable in the network (http); better: {https}");
            }
            Check::Failed(problem) => {
                failed = true;
                println!("{name}: {problem}");
            }
        }
    }
    if failed {
        return Err("a server does not answer".into());
    }
    Ok(())
}

fn play(query: &str) -> Result<(), String> {
    let player = open()?;
    let first = player
        .library()
        .search(query, 1)
        .map_err(|e| e.to_string())?
        .songs
        .pop();
    let song = first.ok_or_else(|| format!("nothing found for \"{query}\""))?;

    if player.library().has_audiomuse() {
        player.choose(Radio);
    } else {
        player.choose(Shuffle);
    }
    player.play(song);
    listen(&player)
}

fn describe(text: &str) -> Result<(), String> {
    let player = open()?;
    let songs = player
        .library()
        .describe(text, DESCRIBE_COUNT)
        .map_err(|e| e.to_string())?;
    if songs.is_empty() {
        return Err(format!("nothing sounds like \"{text}\""));
    }
    player.play_list(songs, 0, Box::new(Silence), Start::Cut, Pause::Keep);
    listen(&player)
}

fn path(from: &str, to: &str) -> Result<(), String> {
    let player = open()?;
    let find = |query: &str| -> Result<klang_player::Song, String> {
        let hit = player
            .library()
            .search(query, 1)
            .map_err(|e| e.to_string())?
            .songs
            .pop();
        hit.ok_or_else(|| format!("nothing found for \"{query}\""))
    };
    let (start, goal) = (find(from)?, find(to)?);
    player.choose(klang_player::Path::new(&goal, PATH_STEPS));
    player.play(start);
    listen(&player)
}

fn mix(a: &Path, b: &Path) -> Result<(), String> {
    let made = klang_player::offline::mix_files(a, b, &settings()?, MIX_AFTER_S)?;
    println!("mixed: {made:?}");
    Ok(())
}

/// Prints what happens and takes one-letter commands from stdin until `q` or the end.
fn listen(player: &Player) -> Result<(), String> {
    let (keys_tx, keys) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut line = String::new();
        while std::io::stdin().read_line(&mut line).is_ok_and(|n| n > 0) {
            if keys_tx.send(line.trim().to_string()).is_err() {
                return;
            }
            line.clear();
        }
    });

    loop {
        let event = player.events().recv_timeout(EVENT_WAIT);
        if let Ok(event) = event
            && show(&event) == Flow::Quit
        {
            return Ok(());
        }
        let Ok(key) = keys.try_recv() else {
            continue;
        };
        match key.as_str() {
            "p" => player.pause(),
            "r" => player.resume(),
            "n" => player.skip(),
            "b" => player.back(),
            "q" => return Ok(()),
            _ => println!("{:?}", player.status()),
        }
    }
}

#[derive(PartialEq)]
enum Flow {
    Go,
    Quit,
}

fn show(event: &Event) -> Flow {
    match event {
        Event::Playing(song) => println!("▶ {} · {}", song.title, song.artist),
        Event::Next(song, made) => println!("  next: {} · {}  ({made:?})", song.title, song.artist),
        Event::Mixing { from, to } => println!("  mixing {} → {}", from.title, to.title),
        Event::Failed { song, why } => println!("  skipped {}: {why}", song.title),
        Event::Trouble(why) => println!("  ! {why}"),
        Event::Title { name, title, .. } => println!("▶ {name}: {title}"),
        // Nothing is saved here, and no camera on.
        Event::DeviceSound | Event::HeadMiddle => {}
        Event::Idle => {
            println!("■ nothing more");
            return Flow::Quit;
        }
    }
    Flow::Go
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `klang-cli play` without a device ends with the reason instead of waiting for ever.
    #[test]
    fn without_an_output_the_program_ends_with_the_reason() {
        let mut said = Some("audio device: no audio output device found".to_string());
        let ended = await_output(|| false, || said.take(), Duration::from_millis(20));

        assert_eq!(
            ended,
            Err("audio device: no audio output device found".into())
        );
    }

    /// What is tried out here is nothing the person has listened to.
    #[test]
    fn trying_out_leaves_the_listening_log_alone() {
        assert_ne!(history_file(), klang_player::history::path());
    }

    #[test]
    fn the_command_line_switches_no_camera_on() {
        let mut asked = Settings::default();
        asked.head.follow = true;
        assert!(!unwatched(asked).head.follow);
    }

    #[test]
    fn with_an_output_the_program_goes_on() {
        assert_eq!(await_output(|| true, || None, Duration::ZERO), Ok(()));
    }
}

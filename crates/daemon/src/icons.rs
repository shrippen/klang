//! klang's own icons for the panel, written as files where the panel can load them: flat in
//! one folder, so Plasma finds and recolours them.

use std::io;
use std::path::{Path, PathBuf};

pub(crate) const PLAYING: &str = "klang-playing";
pub(crate) const PAUSED: &str = "klang-paused";
const FOLDER: &str = "icons";
const ENDING: &str = "svg";
const FILES: [(&str, &str); 2] = [
    (PLAYING, include_str!("../icons/klang-playing.svg")),
    (PAUSED, include_str!("../icons/klang-paused.svg")),
];

/// Writes the icons below `cache`; their folder, or none if that failed.
pub(crate) fn write(cache: &Path) -> Option<PathBuf> {
    let folder = cache.join(FOLDER);
    match write_into(&folder) {
        Ok(()) => Some(folder),
        Err(why) => {
            log::warn!("klang's icons are not written: {why}");
            None
        }
    }
}

fn write_into(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (name, svg) in FILES {
        std::fs::write(folder.join(name).with_extension(ENDING), svg)?;
    }
    Ok(())
}

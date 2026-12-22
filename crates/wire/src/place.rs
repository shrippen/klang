//! Where window and service meet: the service's socket.

use std::ffi::OsString;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// Names the socket instead of the default place, e.g. for a test run.
const SOCKET_VAR: &str = "KLANG_SOCKET";
const RUNTIME_VAR: &str = "XDG_RUNTIME_DIR";
/// klang's folder below the runtime folder, and the socket in it.
const FOLDER: &str = "klang";
const SOCKET: &str = "klang.sock";
const DEMO_SOCKET: &str = "demo.sock";
/// The exit code of a klangd that waited in vain for the one before to end.
pub const BUSY_EXIT: u8 = 75;
/// The user only.
const FOLDER_MODE: u32 = 0o700;
/// What a mode grants group and others.
const OTHERS: u32 = 0o077;

/// Whose library a service plays. Each has its own service, so the demo opens beside the
/// person's klang and never reaches it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum World {
    Person,
    Demo,
}

/// The socket's path: `KLANG_SOCKET`, else `$XDG_RUNTIME_DIR/klang/klang.sock` (the demo's:
/// `demo.sock`). The default folder is made; one that others could have a hand in is refused.
pub fn socket(world: World) -> io::Result<PathBuf> {
    let set = std::env::var_os(SOCKET_VAR);
    socket_in(world, set, std::env::var_os(RUNTIME_VAR))
}

fn socket_in(
    world: World,
    set: Option<OsString>,
    runtime: Option<OsString>,
) -> io::Result<PathBuf> {
    if let Some(set) = set.filter(|set| !set.is_empty()) {
        return Ok(set.into());
    }
    let runtime = runtime.filter(|runtime| !runtime.is_empty());
    let Some(runtime) = runtime else {
        let why = format!("no place for the socket: neither {SOCKET_VAR} nor {RUNTIME_VAR} is set");
        return Err(io::Error::new(io::ErrorKind::NotFound, why));
    };

    let folder = Path::new(&runtime).join(FOLDER);
    own_folder(&folder)?;
    Ok(folder.join(match world {
        World::Person => SOCKET,
        World::Demo => DEMO_SOCKET,
    }))
}

/// Makes `folder` for the user alone, or checks that the one there is so.
fn own_folder(folder: &Path) -> io::Result<()> {
    match std::fs::DirBuilder::new().mode(FOLDER_MODE).create(folder) {
        Err(why) if why.kind() != io::ErrorKind::AlreadyExists => return Err(why),
        _ => {}
    }

    // Of a link itself, not of where it leads.
    let found = std::fs::symlink_metadata(folder)?;
    // The process's own folder belongs to the user it runs as.
    let user = std::fs::metadata("/proc/self")?.uid();
    let fault = if !found.is_dir() {
        "is no folder"
    } else if found.uid() != user {
        "belongs to another user"
    } else if found.permissions().mode() & OTHERS != 0 {
        "is open to others"
    } else {
        return Ok(());
    };
    let why = format!("{} {fault}", folder.display());
    Err(io::Error::new(io::ErrorKind::PermissionDenied, why))
}

//! What a folder of presets holds, for the settings, without a picture: what
//! `preset_folder.cpp` calls on a thread of its own.

use std::path::PathBuf;

use klang_milkdrop::Shelf;

use super::Utf8;

#[repr(C)]
struct Count {
    presets: i32,
    exists: bool,
    cut: bool,
}

fn count(folder: &str) -> Count {
    let folder = PathBuf::from(folder);
    if !folder.is_dir() {
        return Count {
            presets: 0,
            exists: false,
            cut: false,
        };
    }
    let shelf = Shelf::scan(&[folder]);
    Count {
        presets: i32::try_from(shelf.presets().len()).unwrap_or(i32::MAX),
        exists: true,
        cut: shelf.cut(),
    }
}

/// Looks through the whole folder: not for the thread of the window.
///
/// # Safety
/// `folder` lives during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn klang_preset_count(folder: &Utf8) -> Count {
    // SAFETY: see above.
    count(unsafe { folder.text() })
}

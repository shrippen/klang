//! The pictures presets ask for by name, from the texture folders of a collection.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use lactea::{Image, TextureProvider};

const ENDINGS: [&str; 5] = ["bmp", "jpeg", "jpg", "png", "tga"];
const MAX_DEPTH: usize = 4;
const MAX_FILES: usize = 4096;
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// Pixels a side: what every card klang draws on can hold.
const MAX_SIDE: u32 = 4096;

pub(crate) struct Textures {
    /// By lowercase name without ending, as presets ask; sorted, as lactea wants the pool.
    files: BTreeMap<String, PathBuf>,
}

impl Textures {
    /// Of two files with one name the one of the earlier folder counts.
    pub(crate) fn scan(folders: &[PathBuf]) -> Textures {
        let mut files = BTreeMap::new();
        let mut seen = HashSet::new();
        for folder in folders {
            collect(folder, 0, &mut seen, &mut files);
        }
        Textures { files }
    }
}

fn collect(
    folder: &Path,
    depth: usize,
    seen: &mut HashSet<PathBuf>,
    files: &mut BTreeMap<String, PathBuf>,
) {
    let Ok(real) = folder.canonicalize() else {
        return;
    };
    if !seen.insert(real) {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
    paths.sort();

    for path in paths {
        if files.len() >= MAX_FILES {
            return;
        }
        if path.is_dir() {
            if depth < MAX_DEPTH {
                collect(&path, depth + 1, seen, files);
            }
            continue;
        }
        let ending = path.extension().unwrap_or_default();
        if !ENDINGS.iter().any(|e| ending.eq_ignore_ascii_case(e)) {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        files.entry(name.to_ascii_lowercase()).or_insert(path);
    }
}

impl TextureProvider for Textures {
    fn load(&mut self, name: &str) -> Option<Image> {
        let path = self.files.get(&name.to_ascii_lowercase())?;
        let kind = fs::metadata(path).ok()?;
        if !kind.is_file() || kind.len() > MAX_BYTES {
            return None;
        }
        let mut reader = image::ImageReader::open(path).ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        reader.limits(limits);
        let picture = match reader.decode() {
            Ok(picture) => picture.into_rgba8(),
            Err(why) => {
                log::warn!("texture {}: {why}", path.display());
                return None;
            }
        };
        Some(Image {
            width: picture.width(),
            height: picture.height(),
            rgba8: picture.into_raw(),
        })
    }

    fn random_pool(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(path: &Path) {
        let file = fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[255, 0, 0, 0, 255, 0]).unwrap();
    }

    #[test]
    fn found_by_name_from_the_folders() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("more")).unwrap();
        picture(&root.path().join("more/Clouds.PNG"));
        fs::write(root.path().join("broken.jpg"), "no picture").unwrap();
        let mut textures = Textures::scan(&[root.path().into(), root.path().join("missing")]);

        assert_eq!(textures.random_pool(), ["broken", "clouds"]);
        let clouds = textures.load("clouds").unwrap();
        assert_eq!((clouds.width, clouds.height), (2, 1));
        assert_eq!(clouds.rgba8, [255, 0, 0, 255, 0, 255, 0, 255]);
        assert!(textures.load("broken").is_none());
        assert!(textures.load("nowhere").is_none());
    }
}

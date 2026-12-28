//! The pictures presets ask for by name, from the texture folders of a collection.
//!
//! ```text
//!  preparing thread:  preset text ─▶ names asked ─▶ decoded `Pictures`
//!  `draw`:            lactea takes them out of `Pictures`, decodes nothing
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use lactea::{Image, TextureProvider};

use crate::{hash, walk};

const ENDINGS: [&str; 5] = ["bmp", "jpeg", "jpg", "png", "tga"];
const MAX_DEPTH: usize = 4;
const MAX_FILES: usize = 4096;
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// Pixels a side: what every card klang draws on can hold.
const MAX_SIDE: u32 = 4096;
/// Pixels of all pictures of one preset: 256 MB. The most one of Cream of the Crop asks of
/// its texture pack is 11 million.
const MAX_PIXELS: u64 = 64 * 1024 * 1024;
/// Before the name of a sampler, and after the key of a shape that names its picture.
const SAMPLER: &str = "sampler_";
const SHAPE: &str = "_image=";
/// `randNN` asks for any picture, `randNN_abc` for one whose name begins with `abc`.
const RANDOM: &str = "rand";

/// The texture files of the folders.
#[derive(Default)]
pub(crate) struct Textures {
    /// By lowercase name without ending, as presets ask.
    files: BTreeMap<String, PathBuf>,
}

/// The pictures of one preset, decoded. What `lactea` asks by name.
#[derive(Default)]
pub(crate) struct Pictures {
    images: BTreeMap<String, Image>,
    /// The names `randNN` may get, sorted as lactea wants them.
    pool: Vec<String>,
}

impl Textures {
    /// Of two files with one name the one of the earlier folder counts.
    #[cfg(test)]
    pub(crate) fn scan(folders: &[PathBuf]) -> Textures {
        Textures::scan_until(folders, &|| false)
    }

    /// Of two files with one name the one of the earlier folder counts. Ends early, with
    /// what it has, once `stop` says so.
    pub(crate) fn scan_until(folders: &[PathBuf], stop: &dyn Fn() -> bool) -> Textures {
        let mut files = BTreeMap::new();
        for folder in folders {
            walk::files_until(folder, MAX_DEPTH, walk::MAX_ENTRIES, stop, &mut |path| {
                add(&mut files, path);
            });
        }
        Textures { files }
    }

    /// The pictures `preset` asks for, as far as they fit; `seed` picks the random ones.
    pub(crate) fn decode(&self, preset: &[u8], seed: u64) -> Pictures {
        self.decode_within(preset, seed, MAX_PIXELS)
    }

    fn decode_within(&self, preset: &[u8], seed: u64, mut pixels: u64) -> Pictures {
        let mut pictures = Pictures::default();
        for asked in names(preset) {
            let random = random_prefix(&asked);
            let name = match random {
                Some(prefix) => self.pick(&asked, prefix, seed),
                None => Some(asked.clone()),
            };
            let Some(name) = name else {
                continue;
            };
            if !pictures.images.contains_key(&name) {
                let Some(image) = self.files.get(&name).and_then(|p| read(p, pixels)) else {
                    continue;
                };
                pixels -= u64::from(image.width) * u64::from(image.height);
                pictures.images.insert(name.clone(), image);
            }
            if random.is_some() {
                pictures.pool.push(name);
            }
        }
        pictures.pool.sort();
        pictures.pool.dedup();
        pictures
    }

    /// One file for the sampler `asked`, the same for the same seed.
    fn pick(&self, asked: &str, prefix: &str, seed: u64) -> Option<String> {
        let fitting: Vec<&String> = self
            .files
            .keys()
            .filter(|k| k.starts_with(prefix))
            .collect();
        let by = hash::content(asked.as_bytes()).wrapping_add(seed);
        let at = by.checked_rem(fitting.len() as u64)?;
        Some(fitting[at as usize].clone())
    }
}

fn add(files: &mut BTreeMap<String, PathBuf>, path: &Path) {
    if files.len() >= MAX_FILES {
        return;
    }
    let ending = path.extension().unwrap_or_default();
    if !ENDINGS.iter().any(|e| ending.eq_ignore_ascii_case(e)) {
        return;
    }
    let Some(name) = path.file_stem().and_then(|n| n.to_str()) else {
        return;
    };
    files
        .entry(name.to_ascii_lowercase())
        .or_insert_with(|| path.to_path_buf());
}

/// The names `preset` asks pictures by, as lactea will: `sampler_fw_clouds` in a shader and
/// `shapecode_0_image=clouds` of a shape both mean `clouds`.
fn names(preset: &[u8]) -> BTreeSet<String> {
    let text = String::from_utf8_lossy(preset).to_ascii_lowercase();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let samplers = text
        .split(SAMPLER)
        .skip(1)
        .filter_map(|rest| rest.split(|c| !word(c)).next());
    let shapes = text
        .split(SHAPE)
        .skip(1)
        .filter_map(|rest| rest.lines().next())
        .map(str::trim);
    samplers
        .chain(shapes)
        .map(unqualified)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Without a prefix like `fw_` that says how to sample (projectM's rule).
fn unqualified(name: &str) -> &str {
    match name.as_bytes() {
        [_, _, b'_', _, ..] => name.get(3..).unwrap_or(name),
        _ => name,
    }
}

/// The prefix a random picture's name must have; None for a name that is not `randNN`.
fn random_prefix(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(RANDOM)?;
    let digits = rest.get(..2)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let after = &rest[2..];
    match after.is_empty() {
        true => Some(""),
        false => after.strip_prefix('_'),
    }
}

/// None for what is no picture or has more than `pixels`.
fn read(path: &Path, pixels: u64) -> Option<Image> {
    let kind = fs::metadata(path).ok()?;
    if !kind.is_file() || kind.len() > MAX_BYTES {
        return None;
    }
    let open = || image::ImageReader::open(path).ok();
    // the header first: nothing too large is decoded
    let (width, height) = open()?.into_dimensions().ok()?;
    if width > MAX_SIDE || height > MAX_SIDE || u64::from(width) * u64::from(height) > pixels {
        return None;
    }
    let picture = match open()?.decode() {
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

impl TextureProvider for Pictures {
    fn load(&mut self, name: &str) -> Option<Image> {
        // lactea keeps what it got: no second copy here
        self.images.remove(&name.to_ascii_lowercase())
    }

    fn random_pool(&self) -> Vec<String> {
        self.pool.clone()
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
        let textures = Textures::scan(&[root.path().into(), root.path().join("missing")]);

        let text =
            b"`sampler sampler_FW_clouds; tex2D(sampler_broken, uv) sampler_nowhere sampler_main";
        let mut pictures = textures.decode(text, 1);
        let clouds = pictures.load("clouds").unwrap();
        assert_eq!((clouds.width, clouds.height), (2, 1));
        assert_eq!(clouds.rgba8, [255, 0, 0, 255, 0, 255, 0, 255]);
        assert!(pictures.load("broken").is_none());
        assert!(pictures.load("nowhere").is_none());
        let mut shape = textures.decode(b"shapecode_0_image=clouds\r\n", 1);
        assert!(shape.load("clouds").is_some());
    }

    #[test]
    fn random_ones_are_picked_and_decoded() {
        let root = tempfile::tempdir().unwrap();
        for name in ["rocks", "sky_a", "sky_b"] {
            picture(&root.path().join(format!("{name}.png")));
        }
        let textures = Textures::scan(&[root.path().into()]);
        let mut pictures = textures.decode(b"sampler_rand00_sky sampler_pw_rand01", 7);
        let pool = pictures.random_pool();
        assert!(pool.iter().any(|n| n.starts_with("sky")), "{pool:?}");
        for name in &pool {
            assert!(pictures.load(name).is_some(), "{name}");
        }
        assert_eq!(
            textures
                .decode(b"sampler_rand00_sky", 7)
                .random_pool()
                .len(),
            1
        );
        assert!(
            textures
                .decode(b"sampler_rand00_none", 7)
                .random_pool()
                .is_empty()
        );
    }

    #[test]
    fn only_so_many_pixels_a_preset() {
        let root = tempfile::tempdir().unwrap();
        for name in ["one", "two", "three"] {
            picture(&root.path().join(format!("{name}.png")));
        }
        let textures = Textures::scan(&[root.path().into()]);
        let text = b"sampler_one sampler_two sampler_three";
        // each has two pixels
        let pictures = textures.decode_within(text, 1, 5);
        assert_eq!(pictures.images.len(), 2);
    }
}

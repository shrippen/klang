//! libfdk-aac, the system's, loaded when it is there: klang neither links nor ships it. It
//! decodes the AAC that symphonia cannot: HE-AAC (SBR, PS) and more than two channels.
//!
//! ```text
//!  access unit ──Fill──▶ [ libfdk-aac ] ──DecodeFrame──▶ 16 bit ──▶ f32 planes
//!                         ▲ configured by an AudioSpecificConfig
//! ```
//! The declarations follow `fdk-aac/aacdecoder_lib.h` of fdk-aac 2.0 (the soname `.so.2`).
//! This is the only module with unsafe code for it.

use std::ffi::{c_int, c_uint, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use libloading::Library;
use symphonia::core::audio::{
    AsGenericAudioBufferRef, Audio, AudioBuffer, AudioMut, AudioSpec, ChannelLabel, Channels,
    GenericAudioBufferRef, Position, layouts,
};
use symphonia::core::errors::Error as Failure;

const LIBRARY: &str = "libfdk-aac.so.2";
/// `TRANSPORT_TYPE`: bare access units.
const TT_MP4_RAW: c_int = 0;
// `AACDEC_PARAM`
const AAC_PCM_LIMITER_ENABLE: c_int = 0x0004;
const AAC_CONCEAL_METHOD: c_int = 0x0100;
const AAC_DRC_REFERENCE_LEVEL: c_int = 0x0202;
const AAC_TPDEC_CLEAR_BUFFER: c_int = 0x0603;
/// `AACDEC_FLUSH`: what the filter banks still hold.
const AACDEC_FLUSH: c_uint = 2;
const AAC_DEC_OK: c_int = 0;
/// What the settings are set to. The limiter would delay and change the level, the default
/// concealment would delay by a frame, loudness normalisation would change the level.
const SETTINGS: [(c_int, c_int); 3] = [
    (AAC_PCM_LIMITER_ENABLE, 0),
    // Noise substitution.
    (AAC_CONCEAL_METHOD, 1),
    // Off.
    (AAC_DRC_REFERENCE_LEVEL, -1),
];
const MOST_CHANNELS: usize = 8;
/// Samples per channel of the longest frame (USAC).
const MOST_FRAMES: usize = 4096;
/// The sampling rates an AudioSpecificConfig names by their place here (ISO 14496-3).
const RATES: [u32; 13] = [
    96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
    7_350,
];
/// The object type of AAC-LC.
const LC: u16 = 2;

// `AUDIO_CHANNEL_TYPE`, at normal height.
const ACT_FRONT: c_int = 1;
const ACT_SIDE: c_int = 2;
const ACT_BACK: c_int = 3;
const ACT_LFE: c_int = 4;

// `FDK_audio.h`: the library's modules.
/// `FDK_MODULE_ID` of the SBR decoder.
const FDK_SBRDEC: c_int = 5;
/// `FDK_MODULE_LAST`: how many entries `aacDecoder_GetLibInfo` may fill.
const FDK_MODULES: usize = 42;
/// `CAPF_SBR_LP | CAPF_SBR_HQ`.
const CAPF_SBR: c_uint = 0x3;

/// `LIB_INFO`, one module.
#[repr(C)]
#[derive(Clone, Copy)]
struct LibInfo {
    title: *const u8,
    build_date: *const u8,
    build_time: *const u8,
    module_id: c_int,
    version: c_int,
    flags: c_uint,
    version_str: [u8; 32],
}

/// Whether a track that wants SBR went without: not yet, so, or so and handed out.
static SBR: AtomicU8 = AtomicU8::new(SBR_UNMET);
const SBR_UNMET: u8 = 0;
const SBR_MISSED: u8 = 1;
const SBR_HANDED_OUT: u8 = 2;

/// The head of `CStreamInfo`, as far as klang reads it; the library owns the whole.
#[repr(C)]
struct StreamInfo {
    sample_rate: c_int,
    frame_size: c_int,
    num_channels: c_int,
    /// `num_channels` of `AUDIO_CHANNEL_TYPE`, one for each plane.
    channel_type: *const c_int,
    /// As many: the channel's number among those of its type.
    channel_indices: *const u8,
    aac_sample_rate: c_int,
    profile: c_int,
    aot: c_int,
    channel_config: c_int,
    bit_rate: c_int,
    aac_samples_per_frame: c_int,
    aac_num_channels: c_int,
    ext_aot: c_int,
    ext_sampling_rate: c_int,
    output_delay: c_uint,
}

type Handle = *mut c_void;

/// The library's functions; it stays loaded as long as klang runs.
struct Api {
    open: unsafe extern "C" fn(c_int, c_uint) -> Handle,
    close: unsafe extern "C" fn(Handle),
    set_param: unsafe extern "C" fn(Handle, c_int, c_int) -> c_int,
    config_raw: unsafe extern "C" fn(Handle, *const *const u8, *const c_uint) -> c_int,
    fill: unsafe extern "C" fn(Handle, *const *const u8, *const c_uint, *mut c_uint) -> c_int,
    decode_frame: unsafe extern "C" fn(Handle, *mut i16, c_int, c_uint) -> c_int,
    stream_info: unsafe extern "C" fn(Handle) -> *const StreamInfo,
    /// Whether it decodes SBR; Fedora's `fdk-aac-free` is built without.
    sbr: bool,
    _library: Library,
}

impl Api {
    fn load(name: &str) -> Result<Api, libloading::Error> {
        // SAFETY: loading runs the library's initialisers; libfdk-aac has none that ask
        // anything of the caller. The signatures are the header's, and the pointers live no
        // longer than the library they are kept with.
        unsafe {
            let library = Library::new(name)?;
            let lib_info: unsafe extern "C" fn(*mut LibInfo) -> c_int =
                *library.get(b"aacDecoder_GetLibInfo\0")?;
            Ok(Api {
                sbr: has_sbr(lib_info),
                open: *library.get(b"aacDecoder_Open\0")?,
                close: *library.get(b"aacDecoder_Close\0")?,
                set_param: *library.get(b"aacDecoder_SetParam\0")?,
                config_raw: *library.get(b"aacDecoder_ConfigRaw\0")?,
                fill: *library.get(b"aacDecoder_Fill\0")?,
                decode_frame: *library.get(b"aacDecoder_DecodeFrame\0")?,
                stream_info: *library.get(b"aacDecoder_GetStreamInfo\0")?,
                _library: library,
            })
        }
    }
}

/// Whether the library lists an SBR decoder among its modules.
///
/// # Safety
/// `lib_info` is `aacDecoder_GetLibInfo` of a loaded library.
unsafe fn has_sbr(lib_info: unsafe extern "C" fn(*mut LibInfo) -> c_int) -> bool {
    let none = LibInfo {
        title: std::ptr::null(),
        build_date: std::ptr::null(),
        build_time: std::ptr::null(),
        module_id: 0,
        version: 0,
        flags: 0,
        version_str: [0; 32],
    };
    let mut modules = [none; FDK_MODULES];
    // SAFETY: as many zeroed entries (module `FDK_NONE`) as the header asks for.
    let why = unsafe { lib_info(modules.as_mut_ptr()) };
    let sbr = |one: &LibInfo| one.module_id == FDK_SBRDEC && one.flags & CAPF_SBR != 0;

    // An error says nothing: no warning then.
    why != 0 || modules.iter().any(sbr)
}

/// The library is there and decodes no SBR: HE-AAC plays at half the rate, without highs.
pub(crate) fn lacks_sbr() -> bool {
    #[cfg(test)]
    if NO_SBR.get() {
        return true;
    }
    api().is_some_and(|api| !api.sbr)
}

pub(crate) fn note_missed_sbr() {
    let (from, to) = (SBR_UNMET, SBR_MISSED);
    let _ = SBR.compare_exchange(from, to, Ordering::Relaxed, Ordering::Relaxed);
}

/// Whether a track went without SBR; true once while klang runs, however many players.
pub fn take_missed_sbr() -> bool {
    let (from, to) = (SBR_MISSED, SBR_HANDED_OUT);
    SBR.compare_exchange(from, to, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
}

#[cfg(test)]
thread_local! {
    static HIDDEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static NO_SBR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `run` as with a library without SBR.
#[cfg(test)]
pub(crate) fn without_sbr<T>(run: impl FnOnce() -> T) -> T {
    NO_SBR.set(true);
    let out = run();
    NO_SBR.set(false);
    out
}

/// Runs `run` as on a system without the library.
#[cfg(test)]
pub(crate) fn hidden<T>(run: impl FnOnce() -> T) -> T {
    HIDDEN.set(true);
    let out = run();
    HIDDEN.set(false);
    out
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    #[cfg(test)]
    if HIDDEN.get() {
        return None;
    }
    API.get_or_init(|| {
        Api::load(LIBRARY)
            .inspect_err(|why| log::info!("no HE-AAC: {why}"))
            .ok()
    })
    .as_ref()
}

pub(crate) fn installed() -> bool {
    api().is_some()
}

/// What an AudioSpecificConfig says past its first object type.
pub(crate) struct Header {
    pub(crate) core_rate: u32,
    /// Behind AAC-LC, SBR is appended and switched on: `13 90 56 e5 a0`.
    pub(crate) appends_sbr: bool,
}

/// An object type that goes on in 6 more bits: none of them is AAC-LC or HE-AAC.
const ESCAPED_OBJECT: u32 = 31;
/// A rate index after which the rate itself follows, in 24 bits.
const SPELLED_RATE: u32 = 15;
/// Says that an extension follows, and SBR's object type within it.
const EXTENSION: u32 = 0x2b7;
const SBR_OBJECT: u32 = 5;

/// None: cut short, an invalid rate or an escaped object type.
pub(crate) fn read_header(config: &[u8]) -> Option<Header> {
    let mut at = 0;
    // The next `count` bits; none past the end.
    let mut bits = |count: usize| {
        (0..count).try_fold(0, |read: u32, _| {
            let bit = config.get(at / 8)? >> (7 - at % 8) & 1;
            at += 1;
            Some(read << 1 | u32::from(bit))
        })
    };

    if bits(5)? == ESCAPED_OBJECT {
        return None;
    }
    let core_rate = match bits(4)? {
        SPELLED_RATE => bits(24)?,
        index => *RATES.get(index as usize)?,
    };
    // AAC-LC goes on with its channels and three flags, all off; then the extension.
    let appends_sbr = bits(4).is_some()
        && bits(3) == Some(0)
        && bits(11) == Some(EXTENSION)
        && bits(5) == Some(SBR_OBJECT)
        && bits(1) == Some(1);

    Some(Header {
        core_rate,
        appends_sbr,
    })
}

/// The AudioSpecificConfig of AAC-LC, for ADTS whose access units come without one:
/// 5 bits object type, 4 bits rate, 4 bits channel configuration.
pub(crate) fn lc_config(rate: u32, channels: usize) -> Option<[u8; 2]> {
    let rate = RATES.iter().position(|&known| known == rate)? as u16;
    // 7 channels have no configuration, 8 (7.1) are number 7.
    let channels = match channels {
        1..=6 => channels as u16,
        8 => 7,
        _ => return None,
    };
    Some((LC << 11 | rate << 7 | channels << 3).to_be_bytes())
}

/// Where each plane's speaker stands, from its type and its number among that type: an odd
/// one out is the centre (number 0), the others are pairs, left first. So 5.1 is front 1, 2,
/// 0, LFE 0, back 0, 1. Heights and the like: only the count is told.
fn speakers(types: &[c_int], indices: &[u8]) -> Channels {
    let label = |(&kind, &index): (&c_int, &u8)| {
        let odd = types.iter().filter(|&&other| other == kind).count() % 2;
        let centre = odd == 1 && index == 0;
        let nth = usize::from(index).saturating_sub(odd);
        let pair = |left, right| if nth % 2 == 0 { left } else { right };
        let position = match kind {
            ACT_LFE => Position::LFE1,
            ACT_FRONT if centre => Position::FRONT_CENTER,
            ACT_FRONT if nth < 2 => pair(Position::FRONT_LEFT, Position::FRONT_RIGHT),
            ACT_FRONT => pair(Position::FRONT_LEFT_CENTER, Position::FRONT_RIGHT_CENTER),
            ACT_SIDE if !centre => pair(Position::SIDE_LEFT, Position::SIDE_RIGHT),
            ACT_BACK if centre => Position::REAR_CENTER,
            ACT_BACK => pair(Position::REAR_LEFT, Position::REAR_RIGHT),
            _ => return None,
        };
        Some(ChannelLabel::Positioned(position))
    };
    let labels: Option<Box<[_]>> = types.iter().zip(indices).map(label).collect();
    labels.map_or(Channels::Discrete(types.len() as u16), Channels::Custom)
}

/// One decoder.
pub(crate) struct Aac {
    api: &'static Api,
    handle: NonNull<c_void>,
    pcm: Vec<i16>,
    out: AudioBuffer<f32>,
    /// Frames of the decoder's delay still to drop at the start; none before the first frame
    /// told it.
    skip: Option<usize>,
    delay: usize,
    /// Frames the delay holds back at the end.
    held: usize,
}

// SAFETY: a decoder instance is bound to no thread, and every use takes `&mut self`.
unsafe impl Send for Aac {}
// SAFETY: there is nothing to reach through `&Aac`.
unsafe impl Sync for Aac {}

impl Drop for Aac {
    fn drop(&mut self) {
        // SAFETY: the handle came from `open` and is closed once.
        unsafe { (self.api.close)(self.handle.as_ptr()) }
    }
}

impl Aac {
    /// A decoder for the stream `config` (an AudioSpecificConfig) describes; none where the
    /// library is not installed.
    pub(crate) fn open(config: &[u8]) -> Option<Result<Aac, String>> {
        let api = api()?;
        Some(Aac::with(api, config))
    }

    fn with(api: &'static Api, config: &[u8]) -> Result<Aac, String> {
        // SAFETY: no preconditions; a null handle is checked.
        let handle = unsafe { (api.open)(TT_MP4_RAW, 1) };
        let handle = NonNull::new(handle).ok_or("libfdk-aac gave no decoder")?;
        let decoder = Aac {
            api,
            handle,
            pcm: vec![0; MOST_FRAMES * MOST_CHANNELS],
            out: AudioBuffer::new(AudioSpec::new(RATES[4], layouts::CHANNEL_LAYOUT_STEREO), 0),
            skip: None,
            delay: 0,
            held: 0,
        };
        for (param, value) in SETTINGS {
            decoder.set(param, value)?;
        }
        // The library takes an empty one and then decodes nothing.
        if config.is_empty() {
            return Err("AAC: no config".into());
        }
        let length = c_uint::try_from(config.len()).map_err(|_| "AAC: config too long")?;
        let config = config.as_ptr();
        // SAFETY: one layer, so one pointer and one length, both alive for the call; the
        // library reads `length` bytes.
        let why = unsafe { (api.config_raw)(handle.as_ptr(), &config, &length) };
        if why != AAC_DEC_OK {
            return Err(format!(
                "libfdk-aac does not take this stream (error {why:#x})"
            ));
        }
        Ok(decoder)
    }

    fn set(&self, param: c_int, value: c_int) -> Result<(), String> {
        // SAFETY: a live handle; the library checks parameter and value.
        let why = unsafe { (self.api.set_param)(self.handle.as_ptr(), param, value) };
        if why != AAC_DEC_OK {
            return Err(format!("libfdk-aac: setting {param:#x} failed ({why:#x})"));
        }
        Ok(())
    }

    /// The frames of one access unit, at the full rate, and by how many frames they begin
    /// before the unit's time (the decoder's delay).
    pub(crate) fn decode(
        &mut self,
        unit: &[u8],
    ) -> Result<(GenericAudioBufferRef<'_>, usize), Failure> {
        if let Err(why) = self.fill(unit).and_then(|()| self.frame(0)) {
            // What is left of the unit must not run into the next.
            let _ = self.set(AAC_TPDEC_CLEAR_BUFFER, 1);
            return Err(Failure::DecodeError(why));
        }
        let drop = self.skip.unwrap_or(0).min(self.out.frames());
        self.skip = self.skip.map(|left| left - drop);
        self.out.trim(drop, 0);
        let lead = self.delay.saturating_sub(drop);
        Ok((self.out.as_generic_audio_buffer_ref(), lead))
    }

    /// Whether a frame was decoded: only then are rate and channels known.
    pub(crate) fn started(&self) -> bool {
        self.skip.is_some()
    }

    /// What the delay still holds, once, at the end of the stream.
    pub(crate) fn tail(&mut self) -> Option<GenericAudioBufferRef<'_>> {
        let held = std::mem::take(&mut self.held);
        if held == 0 || self.frame(AACDEC_FLUSH).is_err() {
            return None;
        }
        let beyond = self.out.frames().saturating_sub(held);
        self.out.trim(0, beyond);
        Some(self.out.as_generic_audio_buffer_ref())
    }

    fn fill(&mut self, unit: &[u8]) -> Result<(), &'static str> {
        let size = c_uint::try_from(unit.len()).map_err(|_| "AAC: access unit too long")?;
        if size == 0 {
            return Err("AAC: empty access unit");
        }
        let (buffer, mut left) = (unit.as_ptr(), size);
        // SAFETY: one layer: one pointer to `size` readable bytes, which the library copies
        // into its own buffer, and the count of those it has not taken.
        let why = unsafe { (self.api.fill)(self.handle.as_ptr(), &buffer, &size, &mut left) };
        if why != AAC_DEC_OK || left != 0 {
            return Err("AAC: access unit not taken");
        }
        Ok(())
    }

    /// One frame into `out`, its length, rate and channels checked.
    fn frame(&mut self, flags: c_uint) -> Result<(), &'static str> {
        let size = c_int::try_from(self.pcm.len()).map_err(|_| "AAC: buffer too long")?;
        // SAFETY: `pcm` takes `size` samples of 16 bits (`INT_PCM`); the library returns an
        // error rather than write more.
        let why = unsafe {
            (self.api.decode_frame)(self.handle.as_ptr(), self.pcm.as_mut_ptr(), size, flags)
        };
        if why != AAC_DEC_OK {
            return Err("AAC: frame does not decode");
        }
        // SAFETY: a live handle; the pointer is into the decoder and read before its next use.
        let info = unsafe { (self.api.stream_info)(self.handle.as_ptr()).as_ref() };
        let info = info.ok_or("AAC: no stream info")?;
        let rate = u32::try_from(info.sample_rate).unwrap_or(0);
        let frames = usize::try_from(info.frame_size).unwrap_or(0);
        let channels = usize::try_from(info.num_channels).unwrap_or(0);
        if rate == 0 || frames > MOST_FRAMES || !(1..=MOST_CHANNELS).contains(&channels) {
            return Err("AAC: impossible frame");
        }
        if self.skip.is_none() {
            let delay = info.output_delay as usize;
            (self.skip, self.held, self.delay) = (Some(delay), delay, delay);
        }

        let layout = match channels {
            1 => layouts::CHANNEL_LAYOUT_MONO,
            2 => layouts::CHANNEL_LAYOUT_STEREO,
            more => {
                if info.channel_type.is_null() || info.channel_indices.is_null() {
                    return Err("AAC: no channel types");
                }
                // SAFETY: both arrays hold one entry for each of the `num_channels` planes
                // and live in the decoder, which is not used while they are read.
                let (types, indices) = unsafe {
                    (
                        std::slice::from_raw_parts(info.channel_type, more),
                        std::slice::from_raw_parts(info.channel_indices, more),
                    )
                };
                speakers(types, indices)
            }
        };
        let spec = AudioSpec::new(rate, layout);
        if *self.out.spec() != spec || self.out.capacity() < frames {
            self.out = AudioBuffer::new(spec, frames);
        }
        self.out.clear();
        self.out.render_uninit(Some(frames));
        self.out
            .copy_from_slice_interleaved(&&self.pcm[..frames * channels]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This machine's libfdk-aac is the full one.
    #[test]
    fn the_library_says_whether_it_has_sbr() {
        if !installed() {
            return;
        }
        assert!(!lacks_sbr());
        assert!(without_sbr(lacks_sbr));
    }

    #[test]
    fn a_library_that_is_not_there_does_not_load() {
        assert!(Api::load("libklang-none.so.2").is_err());
    }

    #[test]
    fn the_config_of_lc() {
        assert_eq!(lc_config(22_050, 2), Some([0x13, 0x90]));
        assert_eq!(lc_config(22_050, 1), Some([0x13, 0x88]));
        assert_eq!(lc_config(12_345, 2), None);
    }

    /// Nothing, junk and a config of junk: an error each, no crash.
    #[test]
    fn junk_is_refused() {
        if !installed() {
            return;
        }
        assert!(Aac::open(&[]).is_some_and(|opened| opened.is_err()));
        let mut decoder = Aac::open(&[0x13, 0x90]).unwrap().unwrap();
        assert!(decoder.decode(&[]).is_err());
        for length in [1, 7, 500, 20_000] {
            let _ = decoder.decode(&vec![0xff; length]);
        }
        assert!(decoder.decode(&[0xff; 3]).is_err());
    }
}

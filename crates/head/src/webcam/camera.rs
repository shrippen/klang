//! A webcam through Video4Linux: small YUYV pictures, 30 a second. They stay in the
//! driver's memory; nothing is copied, kept or sent.

use std::collections::VecDeque;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use v4l::buffer::Type;
use v4l::capability::Flags;
use v4l::context::Node;
use v4l::framesize::FrameSizeEnum;
use v4l::io::mmap::Stream;
use v4l::io::traits::CaptureStream;
use v4l::video::Capture;
use v4l::video::capture::Parameters;
use v4l::{Device, FourCC};

use super::picture::Picture;
use crate::{Format, Trouble};

/// What every webcam sends uncompressed at small sizes.
const YUYV: &[u8; 4] = b"YUYV";
/// The narrowest picture taken: a face an arm's length away still fills the model's piece.
const WIDTH: u32 = 640;
const PER_SECOND: u32 = 30;
/// Pictures the driver holds. With more, a slow computer would see old ones.
const BUFFERS: u32 = 2;
/// The longest wait for a picture; a camera needs up to a second for its first.
const WAIT: Duration = Duration::from_secs(3);
/// Linux' "device or resource busy".
const BUSY: i32 = 16;
/// Pictures a driver's stamps are set against the arrivals of: three seconds of them, so that
/// two clocks that drift apart do no harm.
const KEPT: usize = 90;
/// No picture is older than this when it arrives; a stamp that says so is wrong.
const TOO_OLD: Duration = Duration::from_secs(1);

pub(super) struct Camera {
    name: String,
    stream: Stream<'static>,
    width: usize,
    height: usize,
    stride: usize,
    format: Format,
    clock: Clock,
    /// When the last picture was taken.
    taken: Instant,
    /// Declared last: the stream ends before its device.
    _device: Device,
}

impl Camera {
    /// The camera called `name`, or the first that sends what klang can read. It films from the
    /// first `next` on.
    pub(super) fn open(name: Option<&str>) -> Result<Camera, Trouble> {
        first(asked(nodes(), name)?, Camera::start)
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    fn start(path: &Path, name: String) -> Result<Camera, Trouble> {
        let device = Device::with_path(path).map_err(trouble)?;
        let (width, height) = size(&device)?;
        let mut format = device.format().map_err(trouble)?;
        (format.width, format.height) = (width, height);
        format.fourcc = FourCC::new(YUYV);
        let format = device.set_format(&format).map_err(trouble)?;
        if format.fourcc != FourCC::new(YUYV) {
            return Err(Trouble::Unfit);
        }
        // One that knows only its own pace is taken at that.
        if let Err(why) = device.set_params(&Parameters::with_fps(PER_SECOND)) {
            log::info!("head: the camera keeps its pace: {why}");
        }

        let pace = device.params().map(|params| params.interval);
        let fps = pace.map_or(0.0, |pace| {
            pace.denominator as f32 / pace.numerator.max(1) as f32
        });

        let mut stream =
            Stream::with_buffers(&device, Type::VideoCapture, BUFFERS).map_err(trouble)?;
        stream.set_timeout(WAIT);
        Ok(Camera {
            name,
            stream,
            width: format.width as usize,
            height: format.height as usize,
            stride: format.stride as usize,
            format: Format {
                width: format.width,
                height: format.height,
                fps,
            },
            clock: Clock::default(),
            taken: Instant::now(),
            _device: device,
        })
    }

    pub(super) fn format(&self) -> Format {
        self.format
    }

    /// When the picture `next` gave last was taken.
    pub(super) fn taken(&self) -> Instant {
        self.taken
    }

    /// Waits for the next picture.
    pub(super) fn next(&mut self) -> Result<Picture<'_>, Trouble> {
        let (width, height, stride) = (self.width, self.height, self.stride);
        let (bytes, about) = CaptureStream::next(&mut self.stream).map_err(trouble)?;
        let stamp = about.timestamp;
        let stamp = Duration::new(stamp.sec.max(0) as u64, 0)
            + Duration::from_micros(stamp.usec.max(0) as u64);
        self.taken = self.clock.taken(stamp, Instant::now());
        Ok(Picture {
            bytes,
            width,
            height,
            stride,
        })
    }
}

/// When pictures were taken, by the driver's stamps. Its clock is not ours: a picture is
/// taken to have come with no delay when its stamp lies least behind its arrival among the last
/// ones, and the others are as much older as they lie further behind. What every picture takes
/// on its way is so not counted.
///
/// ```text
///  stamps   0     33    66    99      arrival - stamp: 2, 2, 32, 2 ─▶ ages 0, 0, 30, 0
///  arrivals 2     35    98    101
/// ```
#[derive(Default)]
struct Clock {
    /// The first arrival: what arrivals are counted from.
    began: Option<Instant>,
    /// Arrival less stamp of the last pictures, in nanoseconds.
    behind: VecDeque<i128>,
    stamp: Duration,
    /// What was said last: no picture is older than the one before.
    said: Option<Instant>,
}

impl Clock {
    /// When the picture stamped `stamp` was taken, having `arrived` then; the arrival where
    /// the stamp is of no use.
    fn taken(&mut self, stamp: Duration, arrived: Instant) -> Instant {
        let taken = self.read(stamp, arrived).unwrap_or(arrived);
        let taken = self.said.map_or(taken, |said| taken.max(said)).min(arrived);
        self.said = Some(taken);
        taken
    }

    /// None for no stamp, one that does not go on, and one that makes the picture absurdly
    /// old: the driver's clock then begins anew.
    fn read(&mut self, stamp: Duration, arrived: Instant) -> Option<Instant> {
        let goes_on = !stamp.is_zero() && stamp > self.stamp;
        self.stamp = stamp;
        if !goes_on {
            self.behind.clear();
            return None;
        }
        let began = *self.began.get_or_insert(arrived);
        let behind = arrived.duration_since(began).as_nanos() as i128 - stamp.as_nanos() as i128;
        if self.behind.len() == KEPT {
            self.behind.pop_front();
        }
        self.behind.push_back(behind);

        let age = behind - self.behind.iter().copied().min()?;
        let age = Duration::from_nanos(u64::try_from(age).ok()?);
        if age > TOO_OLD {
            self.behind = VecDeque::from([behind]);
            return None;
        }
        arrived.checked_sub(age)
    }
}

/// The names of the cameras there are.
pub(crate) fn names() -> Vec<String> {
    let mut names: Vec<String> = nodes().into_iter().map(|(_, name)| name).collect();
    // One camera may have several nodes.
    names.dedup();
    names
}

/// The cameras' files and names in their order. None is switched on.
fn nodes() -> Vec<(PathBuf, String)> {
    listed()
        .into_iter()
        .filter(|(path, _)| films(path))
        .collect()
}

/// The video devices the system lists, in their order.
#[cfg(not(test))]
fn listed() -> Vec<(PathBuf, String)> {
    named(v4l::context::enum_devices())
}

/// The entries in the order of their numbers, with their names.
fn named(mut nodes: Vec<Node>) -> Vec<(PathBuf, String)> {
    nodes.retain(|node| numbered(node.path()));
    nodes.sort_by_key(|node| node.index());
    nodes
        .into_iter()
        .map(|node| {
            let name = node.name();
            (node.path().to_path_buf(), name.unwrap_or_default())
        })
        .collect()
}

/// Whether v4l can read a number from the entry's name; it panics where it cannot.
fn numbered(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let digits: String = name.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<usize>().is_ok()
}

/// No test opens a camera of this computer, not even to ask what it can: a made-up one.
#[cfg(test)]
fn listed() -> Vec<(PathBuf, String)> {
    vec![("/nonexistent/video0".into(), "Test camera".into())]
}

/// A camera's further nodes carry only data about its pictures.
fn films(path: &Path) -> bool {
    let caps = Device::with_path(path).and_then(|device| device.query_caps());
    may_film(&caps.map(|caps| caps.capabilities))
}

fn may_film(caps: &io::Result<Flags>) -> bool {
    match caps {
        Ok(caps) => caps.contains(Flags::VIDEO_CAPTURE),
        // Not dropped: opening it says what is wrong.
        Err(_) => true,
    }
}

/// The nodes to try for the camera called `name`, or for any. No other stands in for a chosen
/// one: nobody is filmed by a camera they did not choose.
fn asked(
    nodes: Vec<(PathBuf, String)>,
    name: Option<&str>,
) -> Result<Vec<(PathBuf, String)>, Trouble> {
    let Some(name) = name else {
        return Ok(nodes);
    };
    let nodes: Vec<_> = nodes
        .into_iter()
        .filter(|(_, called)| called == name)
        .collect();
    match nodes.is_empty() {
        true => Err(Trouble::Gone),
        false => Ok(nodes),
    }
}

/// The first camera that `start` gets going. Only one klang could never use is passed over:
/// where the first is busy, in a video call say, no other begins to film.
fn first<T>(
    nodes: Vec<(PathBuf, String)>,
    start: impl Fn(&Path, String) -> Result<T, Trouble>,
) -> Result<T, Trouble> {
    let mut first = Trouble::NoCamera;
    for (path, name) in nodes {
        match start(&path, name) {
            Ok(camera) => return Ok(camera),
            Err(why @ (Trouble::Unfit | Trouble::NoCamera)) => first = why,
            Err(why) => return Err(why),
        }
    }
    Err(first)
}

/// The smallest picture that is wide enough, else the widest.
fn size(device: &Device) -> Result<(u32, u32), Trouble> {
    let sizes = device
        .enum_framesizes(FourCC::new(YUYV))
        .map_err(|_| Trouble::Unfit)?;
    let sizes: Vec<(u32, u32)> = sizes
        .into_iter()
        .flat_map(|size| match size.size {
            FrameSizeEnum::Discrete(size) => vec![(size.width, size.height)],
            // Any size will do: the common one.
            FrameSizeEnum::Stepwise(_) => vec![(WIDTH, WIDTH * 3 / 4)],
        })
        .collect();
    pick(&sizes).ok_or(Trouble::Unfit)
}

fn pick(sizes: &[(u32, u32)]) -> Option<(u32, u32)> {
    let enough = sizes.iter().filter(|(width, _)| *width >= WIDTH);
    // Of two as wide the higher one shows more of the person.
    enough
        .min_by_key(|(width, height)| (*width, u32::MAX - height))
        .or_else(|| sizes.iter().max())
        .copied()
}

fn trouble(why: io::Error) -> Trouble {
    match (why.kind(), why.raw_os_error()) {
        (ErrorKind::PermissionDenied, _) => Trouble::Denied,
        (ErrorKind::NotFound, _) => Trouble::NoCamera,
        (ErrorKind::ResourceBusy, _) | (_, Some(BUSY)) => Trouble::Busy,
        _ => Trouble::Failed(why.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_test_reaches_the_systems_cameras() {
        assert_eq!(names(), ["Test camera"]);
        assert!(nodes().iter().all(|(path, _)| !path.starts_with("/dev")));
    }

    /// udev may link a camera as `video-cam`: v4l panics over a name without a number.
    #[test]
    fn an_entry_without_a_number_hides_no_camera() {
        // Only made of names: nothing under /dev is looked at.
        let nodes = [
            "video-cam",
            "video999",
            "video",
            "video99999999999999999999",
        ];
        let nodes = nodes.map(|name| Node::new(Path::new("/nonexistent").join(name)));
        let found: Vec<_> = named(nodes.into())
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(found, [Path::new("/nonexistent/video999")]);
    }

    fn ms(part: u64) -> Duration {
        Duration::from_millis(part)
    }

    /// How long before its arrival each picture is said to be taken, in milliseconds.
    fn ages(looks: &[(u64, u64)]) -> Vec<u64> {
        let mut clock = Clock::default();
        let began = Instant::now();
        let mut before = began;
        looks
            .iter()
            .map(|(stamp, arrived)| {
                let arrived = began + ms(*arrived);
                let taken = clock.taken(ms(*stamp), arrived);
                assert!(taken <= arrived, "taken after it arrived");
                assert!(taken >= before.min(arrived), "backwards");
                before = taken;
                ((arrived - taken).as_secs_f64() * 1000.0).round() as u64
            })
            .collect()
    }

    /// Stamped 33 ms apart on a clock of its own; the third arrives 30 ms late.
    #[test]
    fn a_late_picture_was_taken_when_the_driver_says() {
        let looks = [(5000, 2), (5033, 35), (5066, 98), (5099, 101)];
        assert_eq!(ages(&looks), [0, 0, 30, 0]);
    }

    /// No stamp, one that runs backwards, one out of the future or from long ago: then the
    /// arrival stands.
    #[test]
    fn a_stamp_of_no_use_gives_the_arrival() {
        assert_eq!(ages(&[(0, 2), (0, 40)]), [0, 0]);
        assert_eq!(ages(&[(5000, 2), (4000, 35), (4000, 70)]), [0, 0, 0]);
        assert_eq!(
            ages(&[(5000, 2), (90_000, 35), (5066, 68), (5099, 101)]),
            [0, 0, 0, 0]
        );
        assert_eq!(ages(&[(5000, 2), (5033, 3000)]), [0, 0]);
    }

    #[test]
    fn the_smallest_picture_wide_enough_is_taken() {
        let sizes = [
            (320, 240),
            (1280, 720),
            (640, 360),
            (640, 480),
            (1920, 1080),
        ];
        assert_eq!(pick(&sizes), Some((640, 480)));
        assert_eq!(pick(&[(160, 120), (320, 240)]), Some((320, 240)));
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn a_camera_klang_may_not_open_is_still_one() {
        assert!(may_film(&Err(ErrorKind::PermissionDenied.into())));
        assert!(may_film(&Ok(Flags::VIDEO_CAPTURE)));
        assert!(!may_film(&Ok(Flags::STREAMING)));
    }

    #[test]
    fn a_chosen_camera_is_never_stood_in_for() {
        let node = |path: &str, name: &str| (PathBuf::from(path), name.to_string());
        let nodes = || vec![node("0", "A"), node("2", "B")];
        assert_eq!(asked(nodes(), None), Ok(nodes()));
        assert_eq!(asked(nodes(), Some("B")), Ok(vec![node("2", "B")]));
        assert_eq!(asked(nodes(), Some("C")), Err(Trouble::Gone));
    }

    /// In a video call the first is taken: the other one in the room films nobody unasked.
    #[test]
    fn no_other_camera_stands_in_for_a_busy_one() {
        let tried = |troubles: &[(&'static str, Trouble)]| {
            let nodes = ["A", "B"].map(|name| (PathBuf::new(), name.to_string()));
            first(nodes.into(), |_, name| {
                let why = troubles.iter().find(|(of, _)| *of == name);
                why.map_or(Ok(name), |(_, why)| Err(why.clone()))
            })
        };
        assert_eq!(tried(&[("A", Trouble::Busy)]), Err(Trouble::Busy));
        assert_eq!(tried(&[("A", Trouble::Denied)]), Err(Trouble::Denied));
        let broken = Trouble::Failed("broken".into());
        assert_eq!(tried(&[("A", broken.clone())]), Err(broken));

        // A laptop's infrared camera comes first at times and sends nothing klang can read.
        assert_eq!(tried(&[("A", Trouble::Unfit)]), Ok("B".into()));
        let both = [("A", Trouble::Unfit), ("B", Trouble::Busy)];
        assert_eq!(tried(&both), Err(Trouble::Busy));
    }

    #[test]
    fn a_busy_camera_is_told_from_a_broken_one() {
        assert_eq!(trouble(io::Error::from_raw_os_error(BUSY)), Trouble::Busy);
        assert_eq!(trouble(ErrorKind::PermissionDenied.into()), Trouble::Denied);
        assert!(matches!(
            trouble(ErrorKind::TimedOut.into()),
            Trouble::Failed(_)
        ));
    }
}

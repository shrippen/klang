//! klang on the session bus as an MPRIS player: media keys, Plasma's media controls and the
//! lock screen find it there. Knows D-Bus and nothing of the player.
//!
//! ```text
//!   Core ── tell(Now) ──▶ thread "mpris" ──▶ signals on the bus
//!   Core ◀── wishes() ─── method calls   ◀── keys, panel
//! ```
//!
//! Without a session bus klang runs as ever, only nobody can reach it that way.

use klang_player::Tempo;
use klang_wire::Show;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use zbus::connection::Builder;
use zbus::object_server::{InterfaceRef, SignalEmitter};
use zbus::{Connection, ObjectPath, Variant, interface};

const PATH: &str = "/org/mpris/MediaPlayer2";
const NAME: &str = "org.mpris.MediaPlayer2.klang";
/// The spec's path for "no track".
const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
const US_PER_S: f64 = 1e6;
/// The spec's rate of a song as it is.
const NORMAL_RATE: f64 = 1.0;
/// The position is told anew only when it is this far from where playing on leads.
const JUMP_S: f64 = 1.0;

/// What somebody on the bus asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Wish {
    /// With Wayland's activation token, where the asker has one.
    Raise(Option<String>, Show),
    Quit,
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Back,
    /// Seconds from here, also backwards.
    SeekBy(f64),
    /// Counts only while `track` (its `Track::path`) is still the one.
    SeekTo {
        track: String,
        at_s: f64,
    },
    Volume(f64),
    /// Song seconds per second.
    Rate(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Playing {
    Yes,
    Paused,
    #[default]
    No,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Track {
    /// A D-Bus object path, its own for every entry of the queue.
    pub(crate) path: String,
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) album: String,
    pub(crate) length_s: f64,
    /// `file://`; empty until the cover is there.
    pub(crate) cover: String,
}

/// What the bus is told.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Now {
    pub(crate) playing: Playing,
    pub(crate) track: Option<Track>,
    pub(crate) position_s: f64,
    pub(crate) volume: f64,
    /// Song seconds per second; none where it cannot be changed, and 1 then.
    pub(crate) rate: Option<f64>,
    pub(crate) can_play: bool,
    pub(crate) can_skip: bool,
    pub(crate) can_seek: bool,
    /// The camera is on, to follow the listener's head.
    pub(crate) films: bool,
}

/// The core's end.
pub(crate) struct Mpris {
    nows: async_channel::Sender<Now>,
    wishes: Receiver<Wish>,
}

impl Mpris {
    /// Goes on the bus in the background.
    pub(crate) fn open() -> Mpris {
        let (nows, told) = async_channel::unbounded();
        let (ask, wishes) = channel();
        let run = move || {
            if let Err(why) = zbus::block_on(serve(told, ask)) {
                log::warn!("no media controls: {why}");
            }
        };
        if let Err(why) = std::thread::Builder::new().name("mpris".into()).spawn(run) {
            log::warn!("no media controls: {why}");
        }
        Mpris { nows, wishes }
    }

    /// On no bus: what the core tells comes out at the other end.
    #[cfg(all(test, feature = "demo"))]
    pub(crate) fn unplugged() -> (Mpris, async_channel::Receiver<Now>) {
        let (nows, told) = async_channel::unbounded();
        (
            Mpris {
                nows,
                wishes: channel().1,
            },
            told,
        )
    }

    pub(crate) fn tell(&self, now: Now) {
        // Fails only once the thread gave up, which it logged.
        let _ = self.nows.try_send(now);
    }

    pub(crate) fn wishes(&self) -> Vec<Wish> {
        self.wishes.try_iter().collect()
    }
}

async fn serve(told: async_channel::Receiver<Now>, ask: Sender<Wish>) -> zbus::Result<()> {
    let heard = Arc::new(Mutex::new(Heard::default()));
    let bus = join(Builder::session, &heard, &ask).await?;
    tell_on(&bus, told, &heard).await
}

/// Takes klang's name on the bus `to` leads to.
async fn join(
    to: impl Fn() -> Builder<'static>,
    heard: &Arc<Mutex<Heard>>,
    ask: &Sender<Wish>,
) -> zbus::Result<Connection> {
    // A second klang runs beside the first, under the name the spec gives it.
    let second = format!("{NAME}.instance{}", std::process::id());
    match with_faces(to().name(NAME), heard, ask).await {
        Err(zbus::Error::NameTaken) => with_faces(to().name(second), heard, ask).await,
        bus => bus,
    }
}

async fn with_faces(
    builder: Builder<'_>,
    heard: &Arc<Mutex<Heard>>,
    ask: &Sender<Wish>,
) -> zbus::Result<Connection> {
    let root = RootFace { ask: ask.clone() };
    let player = PlayerFace {
        heard: heard.clone(),
        ask: ask.clone(),
    };
    // As zbus has it, a newcomer would take the name from who holds it.
    builder
        .allow_name_replacements(false)
        .replace_existing_names(false)
        .serve_at(PATH, root)
        .serve_at(PATH, player)
        .build()
        .await
}

/// Passes on what the core tells until it closes.
async fn tell_on(
    bus: &Connection,
    told: async_channel::Receiver<Now>,
    heard: &Mutex<Heard>,
) -> zbus::Result<()> {
    let face: InterfaceRef<PlayerFace> = bus.object_server().interface(PATH).await?;
    while let Ok(now) = told.recv().await {
        let before = lock(heard).replace(now.clone());
        signal(&face, &before, &now).await?;
    }
    Ok(())
}

/// Signals what changed, and a position that playing on does not explain.
async fn signal(face: &InterfaceRef<PlayerFace>, before: &Heard, now: &Now) -> zbus::Result<()> {
    let to = face.signal_emitter();
    let player = face.get().await;
    let was = &before.now;
    if was.track != now.track {
        player.metadata_changed(to).await?;
    }
    if was.playing != now.playing {
        player.playback_status_changed(to).await?;
    }
    if was.volume != now.volume {
        player.volume_changed(to).await?;
    }
    if was.rate != now.rate {
        player.rate_changed(to).await?;
        player.minimum_rate_changed(to).await?;
        player.maximum_rate_changed(to).await?;
    }
    signal_abilities(&player, to, was, now).await?;
    if before.seeked(now) {
        PlayerFace::seeked(to, us(now.position_s)).await?;
    }
    Ok(())
}

/// What the buttons in a panel may do.
async fn signal_abilities(
    player: &PlayerFace,
    to: &SignalEmitter<'_>,
    was: &Now,
    now: &Now,
) -> zbus::Result<()> {
    if was.can_play != now.can_play {
        player.can_play_changed(to).await?;
        player.can_pause_changed(to).await?;
    }
    if was.can_skip != now.can_skip {
        player.can_go_next_changed(to).await?;
        player.can_go_previous_changed(to).await?;
    }
    if was.can_seek != now.can_seek {
        player.can_seek_changed(to).await?;
    }
    Ok(())
}

/// The last word of the core, and when it came.
#[derive(Clone)]
struct Heard {
    now: Now,
    at: Instant,
    /// Jumped, or began, and not running since.
    stands: bool,
}

impl Default for Heard {
    fn default() -> Heard {
        Heard {
            now: Now::default(),
            at: Instant::now(),
            stands: false,
        }
    }
}

impl Heard {
    fn replace(&mut self, now: Now) -> Heard {
        let anew = self.begins(&now);
        let next = Heard {
            stands: anew || (self.stands && !self.runs(&now)),
            now,
            at: Instant::now(),
        };
        std::mem::replace(self, next)
    }

    /// Whether `now` jumps, is another song or plays on again: its place may stand until
    /// it is heard.
    fn begins(&self, now: &Now) -> bool {
        let path = |now: &Now| now.track.as_ref().map(|track| track.path.clone());
        let resumed = now.playing == Playing::Yes && self.now.playing != Playing::Yes;
        self.jumped(now) || resumed || path(&self.now) != path(now)
    }

    /// Whether a place that stood runs with `now`.
    fn runs(&self, now: &Now) -> bool {
        let on = now.playing == Playing::Yes && now.position_s > self.now.position_s;
        self.stands && on && !self.begins(now)
    }

    /// Whether a client that works the place out by itself is to be told it: after a
    /// jump, and once more when a place that stood runs again.
    fn seeked(&self, now: &Now) -> bool {
        self.jumped(now) || self.runs(now)
    }

    /// Where the song is by now.
    fn position_s(&self) -> f64 {
        match self.now.playing {
            Playing::Yes => {
                let rate = self.now.rate.unwrap_or(NORMAL_RATE);
                self.now.position_s + self.at.elapsed().as_secs_f64() * rate
            }
            _ => self.now.position_s,
        }
    }

    fn jumped(&self, now: &Now) -> bool {
        let path = |now: &Now| now.track.as_ref().map(|track| track.path.clone());
        // Another track is taken to begin at its start.
        let expected = match path(&self.now) == path(now) {
            true => self.position_s(),
            false => 0.0,
        };
        (now.position_s - expected).abs() > JUMP_S
    }
}

fn lock(heard: &Mutex<Heard>) -> std::sync::MutexGuard<'_, Heard> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

fn us(seconds: f64) -> i64 {
    (seconds * US_PER_S) as i64
}

/// `org.mpris.MediaPlayer2`: the program.
struct RootFace {
    ask: Sender<Wish>,
}

#[interface(name = "org.mpris.MediaPlayer2")]
impl RootFace {
    fn raise(&self) {
        let _ = self.ask.send(Wish::Raise(None, Show::Window));
    }

    fn quit(&self) {
        let _ = self.ask.send(Wish::Quit);
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> String {
        "klang".into()
    }

    /// Whose symbol the desktop shows beside what plays.
    #[zbus(property)]
    fn desktop_entry(&self) -> String {
        crate::DESKTOP_ENTRY.into()
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

/// `org.mpris.MediaPlayer2.Player`: what plays.
struct PlayerFace {
    heard: Arc<Mutex<Heard>>,
    ask: Sender<Wish>,
}

impl PlayerFace {
    fn now(&self) -> Now {
        lock(&self.heard).now.clone()
    }

    fn wish(&self, wish: Wish) {
        let _ = self.ask.send(wish);
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerFace {
    fn next(&self) {
        self.wish(Wish::Next);
    }

    fn previous(&self) {
        self.wish(Wish::Back);
    }

    fn pause(&self) {
        self.wish(Wish::Pause);
    }

    fn play_pause(&self) {
        self.wish(Wish::PlayPause);
    }

    fn stop(&self) {
        self.wish(Wish::Stop);
    }

    fn play(&self) {
        self.wish(Wish::Play);
    }

    fn seek(&self, offset: i64) {
        self.wish(Wish::SeekBy(offset as f64 / US_PER_S));
    }

    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        self.wish(Wish::SeekTo {
            track: track_id.to_string(),
            at_s: position as f64 / US_PER_S,
        });
    }

    fn open_uri(&self, _uri: &str) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::NotSupported(
            "klang plays its library only".into(),
        ))
    }

    #[zbus(signal)]
    async fn seeked(to: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> String {
        match self.now().playing {
            Playing::Yes => "Playing",
            Playing::Paused => "Paused",
            Playing::No => "Stopped",
        }
        .into()
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.now().rate.unwrap_or(NORMAL_RATE)
    }

    /// The spec: 0 is a pause; where the rate cannot change, others do nothing.
    #[zbus(property)]
    fn set_rate(&self, rate: f64) {
        match rate == 0.0 {
            true => self.wish(Wish::Pause),
            false => self.wish(Wish::Rate(rate)),
        }
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        let offered = self.now().rate.map(|_| Tempo::of(Tempo::MIN).ratio());
        offered.unwrap_or(NORMAL_RATE)
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        let offered = self.now().rate.map(|_| Tempo::of(Tempo::MAX).ratio());
        offered.unwrap_or(NORMAL_RATE)
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, Variant<'static>> {
        metadata(self.now().track)
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.now().volume
    }

    #[zbus(property)]
    fn set_volume(&self, volume: f64) {
        self.wish(Wish::Volume(volume));
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        us(lock(&self.heard).position_s())
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.now().can_skip
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.now().can_skip
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.now().can_play
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.now().can_play
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.now().can_seek
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

/// The track under the names the spec gives its parts; what is not known is left out.
fn metadata(track: Option<Track>) -> HashMap<String, Variant<'static>> {
    let mut out = HashMap::new();
    let path = track.as_ref().map_or(NO_TRACK, |track| &track.path);
    let path = ObjectPath::try_from(path.to_string())
        .unwrap_or_else(|_| ObjectPath::from_static_str_unchecked(NO_TRACK));
    out.insert("mpris:trackid".to_string(), Variant::from(path));
    let Some(track) = track else {
        return out;
    };

    out.insert("xesam:title".into(), Variant::from(track.title));
    if track.length_s > 0.0 {
        out.insert("mpris:length".into(), Variant::from(us(track.length_s)));
    }
    if !track.artist.is_empty() {
        out.insert("xesam:artist".into(), Variant::from(vec![track.artist]));
    }
    if !track.album.is_empty() {
        out.insert("xesam:album".into(), Variant::from(track.album));
    }
    if !track.cover.is_empty() {
        out.insert("mpris:artUrl".into(), Variant::from(track.cover));
    }
    out
}

#[cfg(test)]
mod tests;

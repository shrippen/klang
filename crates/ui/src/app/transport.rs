//! The commands that change what plays: songs, scenes, the queue's order and the transport.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::{
    After, Change, Command, Feed, Guests, HeadWish, Play, Repeat, SleepKind, Transport, What,
};

use super::{list, qobject, s};

impl qobject::KlangApp {
    pub(super) fn play(self: Pin<&mut Self>, id: &QString) {
        self.tell(Command::Play(Play::List {
            ids: vec![s(id)],
            fade: 0.0,
            after: After::Next,
        }));
    }

    pub(super) fn radio(self: Pin<&mut Self>, what: &QString, id: &QString) -> i32 {
        let what = What::parse(&s(what));
        let radio = klang_wire::Endless::Radio { what, id: s(id) };
        self.id_of(klang_wire::Load::Endless(radio))
    }

    pub(super) fn play_list(self: Pin<&mut Self>, ids: &QString, fade: f64, after: &QString) {
        self.tell(Command::Play(Play::List {
            ids: list(ids),
            fade,
            after: After::parse(&s(after)),
        }));
    }

    pub(super) fn queue_list(self: Pin<&mut Self>, ids: &QString) {
        self.tell(Command::Play(Play::Follow { ids: list(ids) }));
    }

    pub(super) fn play_from(
        self: Pin<&mut Self>,
        ids: &QString,
        at: i32,
        after: &QString,
        guests: &QString,
    ) {
        self.tell(Command::Play(Play::From {
            ids: list(ids),
            at: at.max(0) as usize,
            after: After::parse(&s(after)),
            guests: Guests::parse(&s(guests)),
        }));
    }

    pub(super) fn take_up(self: Pin<&mut Self>, id: i32) {
        self.tell(Command::Transport(Transport::TakeUp { id: id as u32 }));
    }

    pub(super) fn undo(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Undo));
    }

    pub(super) fn forget(self: Pin<&mut Self>, id: i32) {
        self.tell(Command::Transport(Transport::Forget { id: id as u32 }));
    }

    pub(super) fn jump(self: Pin<&mut Self>, key: i32) {
        self.tell(Command::Transport(Transport::Jump { key: key as u32 }));
    }

    pub(super) fn skip(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Skip));
    }

    pub(super) fn back(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Back));
    }

    pub(super) fn fade_to(self: Pin<&mut Self>, id: &QString, fade: f64) {
        self.tell(Command::Play(Play::FadeTo { id: s(id), fade }));
    }

    pub(super) fn scene(self: Pin<&mut Self>, parts: &QString, fade: f64) {
        self.tell(Command::Play(Play::Scene {
            parts: serde_json::from_str(&s(parts)).unwrap_or_default(),
            fade,
        }));
    }

    pub(super) fn to_queue(self: Pin<&mut Self>, fade: f64) {
        self.tell(Command::Play(Play::ToQueue { fade }));
    }

    pub(super) fn leave_live(self: Pin<&mut Self>) {
        self.tell(Command::Play(Play::LeaveLive));
    }

    pub(super) fn ambience(self: Pin<&mut Self>, mode: &QString, fade: f64) {
        self.tell(Command::Play(Play::Ambience {
            mode: s(mode),
            fade,
        }));
    }

    pub(super) fn set_tempo(self: Pin<&mut Self>, percent: i32) {
        // Out of u16's range is out of the player's too: it clamps.
        let percent = percent.clamp(0, i32::from(u16::MAX)) as u16;
        self.tell(Command::Transport(Transport::Tempo { percent }));
    }

    pub(super) fn sleep(self: Pin<&mut Self>, kind: &QString, minutes: f64) {
        let kind = SleepKind::parse(&s(kind));
        self.tell(Command::Play(Play::Sleep { kind, minutes }));
    }

    pub(super) fn shuffle(self: Pin<&mut Self>) {
        self.tell(Command::Queue(Change::Shuffle));
    }

    pub(super) fn repeat(self: Pin<&mut Self>, mode: &QString) {
        self.tell(Command::Queue(Change::Repeat(Repeat::parse(&s(mode)))));
    }

    pub(super) fn pause(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Pause));
    }

    pub(super) fn resume(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Resume));
    }

    pub(super) fn stop(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Stop));
    }

    pub(super) fn head_wish(self: Pin<&mut Self>, wish: &QString) {
        let wish = match s(wish).as_str() {
            "front" => return self.tell(Command::Transport(Transport::CentreHead)),
            "watch" => return self.tell(Command::HeadFeed(Feed::On)),
            "unwatch" => return self.tell(Command::HeadFeed(Feed::Off)),
            "test" => HeadWish::Test,
            "calibrate" => HeadWish::Calibrate,
            "reset" => HeadWish::Reset,
            // Also what no page says: the camera goes off.
            _ => HeadWish::Done,
        };
        self.tell(Command::Transport(Transport::Head { wish }));
    }

    pub(super) fn reopen_output(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Reopen));
    }

    pub(super) fn seek(self: Pin<&mut Self>, seconds: f64) {
        self.tell(Command::Transport(Transport::Seek { seconds }));
    }
}

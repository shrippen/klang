//! What the window itself asks: the service's start and end, how the window stands, covers,
//! settings and what runs beside the music.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::{Collection, Command, FullScreen, Reply, Window};
use serde_json::{Map, Value};

use super::{qobject, s};

impl qobject::KlangApp {
    pub(super) fn start(mut self: Pin<&mut Self>) {
        self.as_mut().set_trouble(QString::default());
        self.tell(Command::Start);
    }

    pub(super) fn raised(self: Pin<&mut Self>) {
        self.link().raised();
    }

    pub(super) fn quit(self: Pin<&mut Self>) {
        self.tell(Command::Quit);
    }

    pub(super) fn reconnect(mut self: Pin<&mut Self>) {
        self.as_mut().set_trouble(QString::default());
        self.tell(Command::Reconnect);
    }

    pub(super) fn drop_history(self: Pin<&mut Self>, id: i32) {
        self.tell(Command::DropHistory { id });
    }

    pub(super) fn connect_haptik(self: Pin<&mut Self>) {
        self.tell(Command::ConnectHaptik);
    }

    pub(super) fn fetch_presets(self: Pin<&mut Self>) {
        self.tell(Command::Presets(Collection::Fetch));
    }

    pub(super) fn stop_presets(self: Pin<&mut Self>) {
        self.tell(Command::Presets(Collection::Stop));
    }

    pub(super) fn cover(self: Pin<&mut Self>, id: &QString, size: i32) -> QString {
        QString::from(&self.link().cover(&s(id), size))
    }

    pub(super) fn set_window_active(self: Pin<&mut Self>, active: bool) {
        self.tell(Command::SetWindow(match active {
            true => Window::Active,
            false => Window::Inactive,
        }));
    }

    pub(super) fn set_full_screen(self: Pin<&mut Self>, open: bool) {
        self.tell(Command::SetFullScreen(match open {
            true => FullScreen::Open,
            false => FullScreen::Closed,
        }));
    }

    pub(super) fn set_window_mini(self: Pin<&mut Self>) {
        self.tell(Command::SetWindow(Window::Mini));
    }

    pub(super) fn set_setting(mut self: Pin<&mut Self>, key: &QString, value: &QString) {
        if let Some(Reply::Json(json)) = self.as_mut().link().set_setting(s(key), s(value)) {
            self.set_settings(QString::from(json.text()));
        }
    }

    /// As `set_setting`, the changes taken together and only while `device` is the one.
    pub(super) fn set_sound(mut self: Pin<&mut Self>, device: &QString, changes: &QString) {
        let device = Some(s(device)).filter(|device| !device.is_empty());
        let Ok(changes) = serde_json::from_str::<Map<String, Value>>(&s(changes)) else {
            return;
        };
        let changes = changes
            .into_iter()
            .map(|(key, value)| (key, value.to_string()));
        let changes = changes.collect();
        if let Some(Reply::Json(json)) = self.as_mut().link().set_sound(device, changes) {
            self.set_settings(QString::from(json.text()));
        }
    }
}

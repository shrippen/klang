//! The catalog's answers for QML: JSON in and out, at once from the loaded catalog.

use std::pin::Pin;

use cxx_qt_lib::QString;

use super::{qobject, s};

impl qobject::KlangApp {
    pub(super) fn nearest(
        self: Pin<&mut Self>,
        valence: f64,
        energy: f64,
        skip: &QString,
    ) -> QString {
        let skip: Vec<String> = serde_json::from_str(&s(skip)).unwrap_or_default();
        QString::from(&self.core().nearest(valence as f32, energy as f32, &skip))
    }

    pub(super) fn nearest_many(
        self: Pin<&mut Self>,
        valence: f64,
        energy: f64,
        bpm: f64,
        count: i32,
        skip: &QString,
    ) -> QString {
        let skip: Vec<String> = serde_json::from_str(&s(skip)).unwrap_or_default();
        let count = count.max(0) as usize;
        QString::from(&self.core().nearest_many(
            valence as f32,
            energy as f32,
            bpm as f32,
            count,
            &skip,
        ))
    }

    pub(super) fn by_tempo(self: Pin<&mut Self>, bpm: f64, skip: &QString) -> QString {
        let skip: Vec<String> = serde_json::from_str(&s(skip)).unwrap_or_default();
        QString::from(&self.core().by_tempo(bpm as f32, &skip))
    }

    pub(super) fn bridge_path(
        self: Pin<&mut Self>,
        from: &QString,
        to: &QString,
        steps: i32,
    ) -> QString {
        QString::from(
            &self
                .core()
                .bridge_path(&s(from), &s(to), steps.max(0) as usize),
        )
    }

    pub(super) fn fill_plan(self: Pin<&mut Self>, seconds: f64, arc: &QString) -> QString {
        let arc: Vec<f32> = serde_json::from_str(&s(arc)).unwrap_or_default();
        QString::from(&self.core().fill_plan(seconds as f32, &arc))
    }
}

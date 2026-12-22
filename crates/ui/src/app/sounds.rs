//! The catalog's answers for QML: JSON in and out, at once from the loaded catalog.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_wire::Query;

use super::{list, qobject, s};

impl qobject::KlangApp {
    pub(super) fn nearest(
        self: Pin<&mut Self>,
        valence: f64,
        energy: f64,
        skip: &QString,
    ) -> QString {
        let query = Query::Nearest {
            valence,
            energy,
            skip: list(skip),
        };
        self.ask(query, "")
    }

    pub(super) fn nearest_many(
        self: Pin<&mut Self>,
        valence: f64,
        energy: f64,
        bpm: f64,
        count: i32,
        skip: &QString,
    ) -> QString {
        let query = Query::NearestMany {
            valence,
            energy,
            bpm,
            count: count.max(0) as usize,
            skip: list(skip),
        };
        self.ask(query, "[]")
    }

    pub(super) fn by_tempo(self: Pin<&mut Self>, bpm: f64, skip: &QString) -> QString {
        let skip = list(skip);
        self.ask(Query::ByTempo { bpm, skip }, "")
    }

    pub(super) fn bridge_path(
        self: Pin<&mut Self>,
        from: &QString,
        to: &QString,
        steps: i32,
    ) -> QString {
        let query = Query::BridgePath {
            from: s(from),
            to: s(to),
            steps: steps.max(0) as usize,
        };
        self.ask(query, "[]")
    }

    pub(super) fn fill_plan(self: Pin<&mut Self>, seconds: f64, arc: &QString) -> QString {
        let arc = serde_json::from_str(&s(arc)).unwrap_or_default();
        self.ask(Query::FillPlan { seconds, arc }, "[]")
    }
}

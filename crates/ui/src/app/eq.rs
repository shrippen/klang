//! The EQ's curve for the settings page: pure maths of `klang-dsp`, so no service is asked.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_dsp::eq::file::{self, Fault};
use klang_dsp::eq::response_db;
use klang_dsp::settings::EqSettings;
use serde_json::{Value, json};

use super::{qobject, s};

/// The rate the curve is worked out for: the common one of sound cards. The device's own
/// may differ, which shows only near the top.
const CURVE_RATE: u32 = 48_000;
/// A profile is a few hundred bytes; what is far larger is something else.
const PROFILE_BYTES: u64 = 64 * 1024;

impl qobject::KlangApp {
    pub(super) fn eq_curve(self: Pin<&mut Self>, eq: &QString, hz: &QString) -> QString {
        QString::from(&curve(&s(eq), &s(hz)))
    }

    pub(super) fn eq_file(self: Pin<&mut Self>, path: &QString) -> QString {
        QString::from(&profile(Path::new(&s(path))).to_string())
    }
}

/// e.g. `curve(r#"{"enabled":true,"bands":[]}"#, "[100.0]")` is "[0.0]".
fn curve(eq: &str, hz: &str) -> String {
    let parsed = serde_json::from_str::<EqSettings>(eq)
        .and_then(|eq| Ok((eq, serde_json::from_str::<Vec<f32>>(hz)?)));
    let Ok((eq, hz)) = parsed else {
        return "[]".to_string();
    };

    serde_json::to_string(&response_db(&eq, CURVE_RATE, &hz)).unwrap_or_else(|_| "[]".to_string())
}

/// The headphone profile in the file at `path`: {preamp, bands} as the settings write them,
/// or {error: "read" | "size" | "no-filters" | "too-many" | "kind" | "line", detail}.
fn profile(path: &Path) -> Value {
    let fault = |error: &str, detail: Value| json!({"error": error, "detail": detail});
    // A pipe or a device would be waited on.
    if !path.is_file() {
        return fault("read", Value::Null);
    }
    let mut text = String::new();
    let read =
        File::open(path).and_then(|file| file.take(PROFILE_BYTES + 1).read_to_string(&mut text));
    if text.len() as u64 > PROFILE_BYTES {
        return fault("size", Value::Null);
    }
    if read.is_err() {
        return fault("read", Value::Null);
    }

    match file::parse(&text) {
        Ok(profile) => json!({"preamp": profile.preamp_db, "bands": profile.bands}),
        Err(Fault::NoFilters) => fault("no-filters", Value::Null),
        Err(Fault::TooMany(count)) => fault("too-many", json!(count)),
        Err(Fault::UnknownKind(kind)) => fault("kind", json!(kind)),
        Err(Fault::Line(line)) => fault("line", json!(line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_of_the_settings_as_qml_writes_them() {
        let eq = r#"{"enabled":true,"bands":[{"kind":"low-shelf","hz":100,"gain-db":6,"q":0.7}]}"#;
        let said: Vec<f32> = serde_json::from_str(&curve(eq, "[20, 10000]")).unwrap();
        assert!((said[0] - 6.0).abs() < 0.2, "{said:?}");
        assert!(said[1].abs() < 0.2, "{said:?}");
    }

    #[test]
    fn a_profile_file_as_qml_takes_it() {
        let example =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../dsp/fixtures/ParametricEQ.txt");
        let said = profile(&example);
        assert_eq!(said["bands"][0]["kind"], "low-shelf");
        assert_eq!(said["bands"][1]["gain-db"], -2.5);
        assert_eq!(said["preamp"].as_f64().map(|db| db as f32), Some(-4.2));
    }

    #[test]
    fn what_is_no_profile_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("eq.txt");
        let error = |path: &Path| profile(path)["error"].as_str().map(str::to_string);
        assert_eq!(error(&file).as_deref(), Some("read"));
        assert_eq!(error(dir.path()).as_deref(), Some("read"));

        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(error(&file).as_deref(), Some("read"));
        std::fs::write(&file, "#".repeat(PROFILE_BYTES as usize + 1)).unwrap();
        assert_eq!(error(&file).as_deref(), Some("size"));
        std::fs::write(&file, "Filter 1: ON BP Fc 1 Hz").unwrap();
        assert_eq!(profile(&file), json!({"error": "kind", "detail": "BP"}));
    }

    #[test]
    fn what_is_no_eq_has_no_curve() {
        assert_eq!(curve("{\"bands\":[{}]}", "[20]"), "[]");
        assert_eq!(curve("{}", "no"), "[]");
    }
}

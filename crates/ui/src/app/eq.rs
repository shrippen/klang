//! The EQ's curve for the settings page: pure maths of `klang-dsp`, so no service is asked.

use std::pin::Pin;

use cxx_qt_lib::QString;
use klang_dsp::eq::response_db;
use klang_dsp::settings::EqSettings;

use super::{qobject, s};

/// The rate the curve is worked out for: the common one of sound cards. The device's own
/// may differ, which shows only near the top.
const CURVE_RATE: u32 = 48_000;

impl qobject::KlangApp {
    pub(super) fn eq_curve(self: Pin<&mut Self>, eq: &QString, hz: &QString) -> QString {
        QString::from(&curve(&s(eq), &s(hz)))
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
    fn what_is_no_eq_has_no_curve() {
        assert_eq!(curve("{\"bands\":[{}]}", "[20]"), "[]");
        assert_eq!(curve("{}", "no"), "[]");
    }
}

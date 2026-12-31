//! What becomes of the listener's head, as the window reads it.

use klang_player::{Calibrating, HeadState, HeadStatus, HeadTrouble, Heed};
use serde_json::{Value, json};

/// {step: "countdown" | "hold" | "done" | "moved" | "unseen" | "failed", left: seconds,
/// trouble, detail: why it "failed", as below}.
fn calibration(how: &Calibrating) -> Value {
    let (step, left, why) = match how {
        Calibrating::Countdown(left) => ("countdown", *left, None),
        Calibrating::Hold => ("hold", 0, None),
        Calibrating::Done => ("done", 0, None),
        Calibrating::Moved => ("moved", 0, None),
        Calibrating::Unseen => ("unseen", 0, None),
        Calibrating::Failed(why) => ("failed", 0, why.as_ref()),
    };
    let (trouble, detail) = named(why);
    json!({"step": step, "left": left, "trouble": trouble, "detail": detail})
}

/// Why a source does not work: its name, and the words that came with it.
fn named(trouble: Option<&HeadTrouble>) -> (Option<&'static str>, Option<&String>) {
    let name = trouble.map(|trouble| match trouble {
        HeadTrouble::NoCamera => "no-camera",
        HeadTrouble::Gone => "gone",
        HeadTrouble::Busy => "busy",
        HeadTrouble::Denied => "denied",
        HeadTrouble::Unfit => "unfit",
        HeadTrouble::Failed(_) => "failed",
    });
    let detail = match trouble {
        Some(HeadTrouble::Failed(why)) => Some(why),
        _ => None,
    };
    (name, detail)
}

/// {state: "off" | "unheard" | "rests" | "opens" | "seen" | "lost" | "failed", trouble:
/// "no-camera" | "gone" | "busy" | "denied" | "unfit" | "failed" | null, detail, yaw: whole degrees to
/// the right or null, cameras: names, camera: the one at work or last, middle: {yaw, pitch} | null
/// (where it stands from the middle set), test, heard, calibration: null | see above}.
pub(super) fn head(status: &HeadStatus) -> Value {
    let (state, yaw, trouble) = match &status.heed {
        Heed::Off => ("off", None, None),
        Heed::Unheard => ("unheard", None, None),
        Heed::Rests => ("rests", None, None),
        Heed::Follows(HeadState::Opening) => ("opens", None, None),
        Heed::Follows(HeadState::Seen(head)) => {
            let yaw = head.yaw.to_degrees().round() as i32;
            ("seen", Some(yaw), None)
        }
        Heed::Follows(HeadState::Lost) => ("lost", None, None),
        Heed::Follows(HeadState::Failed(trouble)) => ("failed", None, Some(trouble)),
    };
    let (named, detail) = named(trouble);
    let middle = status
        .middle
        .map(|(yaw, pitch)| json!({"yaw": yaw.round() as i32, "pitch": pitch.round() as i32}));
    json!({
        "state": state, "yaw": yaw, "trouble": named, "detail": detail,
        "cameras": status.cameras, "camera": status.camera, "middle": middle,
        "test": status.test, "heard": status.heard,
        "calibration": status.calibration.as_ref().map(calibration),
    })
}

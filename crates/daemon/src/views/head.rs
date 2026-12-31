//! What becomes of the listener's head, as the window reads it.

use klang_player::{HeadState, HeadStatus, HeadTrouble, Heed};
use serde_json::{Value, json};

/// {state: "off" | "unheard" | "rests" | "opens" | "seen" | "lost" | "failed", trouble:
/// "no-camera" | "gone" | "busy" | "denied" | "unfit" | "failed" | null, detail, yaw: whole degrees to
/// the right or null, cameras: names}.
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
    let named = trouble.map(|trouble| match trouble {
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
    json!({"state": state, "yaw": yaw, "trouble": named, "detail": detail, "cameras": status.cameras})
}

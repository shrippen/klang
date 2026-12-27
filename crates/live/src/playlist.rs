//! The list files stations hand out instead of their stream (`.m3u`, `.pls`), and HLS
//! (`.m3u8`), which klang does not play.

/// What HLS lists hold and plain ones do not.
const HLS_TAG: &str = "#EXT-X-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    M3u,
    Pls,
    Hls,
}

/// Whether the answer is a list: by its MIME type, else, where that names no audio, by the
/// name in the address.
pub(crate) fn kind(content_type: &str, address: &str) -> Option<Kind> {
    let content_type = content_type.to_ascii_lowercase();
    let mime = content_type.split(';').next().unwrap_or_default().trim();
    match mime {
        "audio/x-scpls" | "audio/scpls" | "application/pls+xml" => return Some(Kind::Pls),
        "audio/x-mpegurl" | "audio/mpegurl" | "application/x-mpegurl" => return Some(Kind::M3u),
        "application/vnd.apple.mpegurl" => return Some(Kind::Hls),
        _ if mime.starts_with("audio/") => return None,
        _ => {}
    }

    let path = address.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let (_, name) = path.rsplit_once('/')?;
    let (_, extension) = name.rsplit_once('.')?;
    match extension.to_ascii_lowercase().as_str() {
        "m3u" => Some(Kind::M3u),
        "pls" => Some(Kind::Pls),
        "m3u8" => Some(Kind::Hls),
        _ => None,
    }
}

/// The first http(s) address of a list; none for HLS or a list without one.
pub(crate) fn first_entry(kind: Kind, text: &str) -> Option<&str> {
    if kind == Kind::Hls || text.contains(HLS_TAG) {
        return None;
    }

    text.lines()
        .map(|line| line.trim_start_matches('\u{feff}').trim())
        .filter_map(|line| match kind {
            Kind::Pls => pls_value(line),
            _ => Some(line),
        })
        .find(|entry| is_web(entry))
}

/// `http://…` of a line `File1=http://…`.
fn pls_value(line: &str) -> Option<&str> {
    let (key, value) = line.split_once('=')?;
    let file = key.trim().get(..4)?.eq_ignore_ascii_case("file");

    file.then(|| value.trim())
}

/// Whether klang may ask `address`.
pub(crate) fn is_web(address: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        address
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

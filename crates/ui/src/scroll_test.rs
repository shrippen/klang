//! Every scrolling view of our QML scrolls as the others do: a view of Qt Quick has a `Wheel`,
//! Kante's scroll area is told the system's lines. Counted per file.

use std::path::Path;

/// Types that scroll by Qt Quick's own rules until a `Wheel` is set on them.
const VIEWS: &[&str] = &[
    "Flickable",
    "ListView",
    "GridView",
    "KanteListView",
    "ScrollView",
    "Kirigami.ScrollablePage",
];
const PIECE: &str = "Wheel";
const AREA: &str = "KanteScrollArea";
const AREA_LINES: &str = "wheelLines:";

/// True for `ListView {`, also behind `component Rows: ` or `delegate: `, and on one line
/// (`Wheel { target: list }`).
fn declares(line: &str, kind: &str) -> bool {
    line.split_once(" {")
        .and_then(|(head, _)| head.rsplit(' ').next())
        .is_some_and(|name| name == kind)
}

#[test]
fn only_the_piece_itself_counts() {
    for line in [
        "Wheel {",
        "Wheel { target: list }",
        "property Wheel pager: Wheel { target: view }",
    ] {
        assert!(declares(line, PIECE), "{line}");
    }
    for line in ["KanteZoomWheel {", "SideWheel { view: list }", "// Wheel"] {
        assert!(!declares(line, PIECE), "{line}");
    }
}

#[test]
fn every_view_scrolls_alike() {
    let mut bare = Vec::new();
    for folder in ["qml", "qml/modes"] {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "qml") || path.ends_with("Wheel.qml") {
                continue;
            }

            let text = std::fs::read_to_string(&path).unwrap();
            let lines = || text.lines().map(str::trim);
            let views = lines()
                .filter(|line| VIEWS.iter().any(|kind| declares(line, kind)))
                .count();
            let pieces = lines().filter(|line| declares(line, PIECE)).count();
            let areas = lines().filter(|line| declares(line, AREA)).count();
            let told = lines().filter(|line| line.starts_with(AREA_LINES)).count();
            if pieces < views || told < areas {
                bare.push(path);
            }
        }
    }
    bare.sort();

    assert!(bare.is_empty(), "a view without its Wheel: {bare:?}");
}

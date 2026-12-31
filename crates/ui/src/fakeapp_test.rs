//! The stand-in the QML mode tests use (`qml/tests/FakeApp.qml`) must say what `KlangApp`
//! says: every command, property and signal of it, with the same inputs, and nothing more
//! but the helpers between its `test-only` markers.

use std::collections::BTreeMap;

const REAL: &str = include_str!("app.rs");
const FAKE: &str = include_str!("../qml/tests/FakeApp.qml");
const TEST_ONLY_BEGIN: &str = "// test-only begin";
const TEST_ONLY_END: &str = "// test-only end";

/// What a QML name carries: the number of inputs (commands, signals) or the QML type
/// (properties).
type Shape = BTreeMap<String, String>;

fn word_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let rest = text.split_once(key)?.1.trim_start();
    let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_')?;
    Some(&rest[..end])
}

fn count_inputs(list: &str) -> usize {
    list.split(',').filter(|p| !p.trim().is_empty()).count()
}

fn qml_type(rust: &str) -> &'static str {
    match rust {
        "QString" => "string",
        "f64" => "real",
        "i32" => "int",
        "bool" => "bool",
        "QUrl" => "url",
        other => panic!("unknown property type {other}"),
    }
}

/// Commands and signals of the Rust bridge: `#[qinvokable]` / `#[qsignal]`, an optional
/// `cxx_name`, then the `fn`.
fn real_calls(marker: &str) -> Shape {
    let mut out = Shape::new();
    for chunk in REAL.split(marker).skip(1) {
        let (head, rest) = chunk.split_once("fn ").expect("fn after marker");
        let name = match word_after(head, "cxx_name = \"") {
            Some(cxx) => cxx.to_string(),
            None => word_after(&format!("fn {rest}"), "fn ")
                .unwrap()
                .to_string(),
        };
        let list = rest.split_once('(').unwrap().1.split_once(')').unwrap().0;
        // The first input is `self`.
        out.insert(name, (count_inputs(list) - 1).to_string());
    }
    out
}

fn real_properties() -> Shape {
    let mut out = Shape::new();
    for chunk in REAL.split("#[qproperty(").skip(1) {
        let spec = chunk.split_once(")]").unwrap().0;
        let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
        let name = match spec.split_once("cxx_name = \"") {
            Some((_, cxx)) => cxx.split('"').next().unwrap(),
            None => parts[1],
        };
        out.insert(name.to_string(), qml_type(parts[0]).to_string());
    }
    out
}

/// The fake's lines outside the `test-only` blocks.
fn fake_lines() -> Vec<&'static str> {
    let mut hidden = false;
    let mut out = Vec::new();
    for line in FAKE.lines() {
        match line.trim() {
            TEST_ONLY_BEGIN => {
                assert!(!hidden, "a second `{TEST_ONLY_BEGIN}` before its end");
                hidden = true;
            }
            TEST_ONLY_END => {
                assert!(hidden, "`{TEST_ONLY_END}` without a begin");
                hidden = false;
            }
            _ if !hidden => out.push(line),
            _ => {}
        }
    }

    // A lost or mistyped end would hide the rest of the fake from the check.
    assert!(!hidden, "`{TEST_ONLY_BEGIN}` without an end");
    out
}

/// QML words before `property` that do not change what is compared.
const MODIFIERS: [&str; 3] = ["readonly ", "required ", "default "];

/// The line without leading space and QML modifiers: "readonly property int x" -> "property int x".
fn bare(line: &str) -> &str {
    let mut rest = line.trim_start();
    while let Some(next) = MODIFIERS.iter().find_map(|m| rest.strip_prefix(m)) {
        rest = next;
    }
    rest
}

fn fake_calls(keyword: &str) -> Shape {
    let mut out = Shape::new();
    for line in fake_lines() {
        let Some(rest) = bare(line).strip_prefix(keyword) else {
            continue;
        };
        // `signal changed` without brackets has no inputs.
        let (name, inputs) = match rest.split_once('(') {
            Some((name, tail)) => (name, count_inputs(tail.split_once(')').unwrap().0)),
            None => (rest, 0),
        };
        out.insert(name.trim().to_string(), inputs.to_string());
    }
    out
}

fn fake_properties() -> Shape {
    let mut out = Shape::new();
    for line in fake_lines() {
        let Some(rest) = bare(line).strip_prefix("property ") else {
            continue;
        };
        let mut words = rest.split_whitespace();
        let kind = words.next().unwrap();
        let name = words.next().unwrap().trim_end_matches(':');
        out.insert(name.to_string(), kind.to_string());
    }
    out
}

/// One line per fake entry the real app lacks or has with other inputs.
fn differences(what: &str, real: &Shape, fake: &Shape) -> Vec<String> {
    let mut out = Vec::new();
    for (name, shape) in fake {
        match real.get(name) {
            None => out.push(format!("{what} {name}: the fake has it, KlangApp does not")),
            Some(r) if r != shape => {
                out.push(format!("{what} {name}: the fake has {shape}, KlangApp {r}"))
            }
            Some(_) => {}
        }
    }
    out
}

#[test]
fn modifiers_and_bare_signals_are_read() {
    assert_eq!(bare("  readonly property int x: 1"), "property int x: 1");
    assert_eq!(bare("required default property var y"), "property var y");
}

/// The check reads the fake's real commands, not only its helpers.
#[test]
fn the_fake_shows_its_commands() {
    let calls = fake_calls("function ");
    assert!(calls.contains_key("loadShelf"), "{calls:?}");
    assert!(calls.contains_key("bridgePath"), "{calls:?}");
}

#[test]
fn fake_matches_klangapp() {
    let mut found = differences(
        "command (inputs)",
        &real_calls("#[qinvokable]"),
        &fake_calls("function "),
    );
    found.extend(differences(
        "signal (inputs)",
        &real_calls("#[qsignal]"),
        &fake_calls("signal "),
    ));
    found.extend(differences(
        "property (type)",
        &real_properties(),
        &fake_properties(),
    ));
    assert!(
        found.is_empty(),
        "FakeApp.qml differs from app.rs:\n{}",
        found.join("\n")
    );
}

/// One line per entry of the real app that the fake lacks.
fn lacking(what: &str, real: &Shape, fake: &Shape) -> Vec<String> {
    let names = real.keys().filter(|name| !fake.contains_key(*name));
    names.map(|name| format!("{what} {name}")).collect()
}

/// A command or property forgotten in the fake would only show once a mode test asks it.
#[test]
fn fake_lacks_nothing_of_klangapp() {
    let mut found = lacking(
        "command",
        &real_calls("#[qinvokable]"),
        &fake_calls("function "),
    );
    found.extend(lacking(
        "signal",
        &real_calls("#[qsignal]"),
        &fake_calls("signal "),
    ));
    found.extend(lacking("property", &real_properties(), &fake_properties()));
    assert!(
        found.is_empty(),
        "FakeApp.qml lacks what app.rs has:\n{}",
        found.join("\n")
    );
}

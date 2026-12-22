//! Plain text out of the HTML a biography comes in.

const ENTITIES: [(&str, &str); 6] = [
    ("&quot;", "\""),
    ("&#39;", "'"),
    ("&apos;", "'"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&amp;", "&"),
];

/// The text of `html`: tags go, links go with their text (Last.fm ends a biography with
/// "Read more on Last.fm"), a few entities are decoded, `<br>` is a line break.
pub(crate) fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut in_link = false;

    while let Some(open) = rest.find('<') {
        if !in_link {
            out.push_str(&rest[..open]);
        }
        let after = &rest[open..];
        // A "<" that never closes is text, not a tag.
        let Some(close) = after.find('>') else {
            rest = after;
            break;
        };
        let tag = after[1..close].trim().to_ascii_lowercase();
        if tag.starts_with("br") {
            out.push('\n');
        } else if tag.starts_with("a ") || tag == "a" {
            in_link = true;
        } else if tag == "/a" {
            in_link = false;
        }
        rest = &after[close + 1..];
    }
    if !in_link {
        out.push_str(rest);
    }

    // `&amp;` last, or "&amp;lt;" would decode twice.
    let decoded = ENTITIES
        .iter()
        .fold(out, |text, (from, to)| text.replace(from, to));

    decoded.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn drops_tags_and_the_trailing_link() {
        let html =
            "Ada <b>Quill</b> plays synth. <a href=\"https://last.fm/x\">Read more on Last.fm</a>";
        assert_eq!(plain(html), "Ada Quill plays synth.");
    }

    #[test]
    fn decodes_entities_once_and_breaks_lines() {
        assert_eq!(plain("Rock &amp; Roll<br/>&amp;lt;"), "Rock & Roll\n&lt;");
    }

    #[test]
    fn plain_text_and_stray_brackets_stay() {
        assert_eq!(plain("  just text  "), "just text");
        assert_eq!(plain("a < b"), "a < b");
    }
}

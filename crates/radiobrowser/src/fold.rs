//! Text as it is compared: small letters without accents, so "Zurich" finds "Zürich" and
//! "hue" finds "Huế".

/// The letters of the town names klang ships, by what they are compared as.
const LETTERS: [(&str, &str); 28] = [
    ("a", "àáâãäåāăąạảấầẩậắằẵ"),
    ("ae", "æ"),
    ("c", "çćč"),
    ("d", "ðďđḍḏḑ"),
    ("e", "èéêëēĕėęěəẽếềễệ"),
    ("g", "ğ"),
    ("h", "ħḥḩẖ"),
    ("i", "ìíîïĩīĭįıḯỉị"),
    ("l", "ĺľł"),
    ("n", "ñńňṅ"),
    ("o", "òóôõöøōŏőơọỏốồổỗộớờợ"),
    ("oe", "œ"),
    ("r", "ŕřṟ"),
    ("s", "śşšșṣ"),
    ("ss", "ß"),
    ("t", "ţťțṭ"),
    ("u", "ùúûüũūŭůűųưụủứừửự"),
    ("y", "ýÿỳỷỹ"),
    ("z", "źżžẕ"),
    ("th", "þ"),
    ("ng", "ŋ"),
    ("tz", "ꜩ"),
    ("f", "ƒ"),
    ("k", "ķ"),
    ("m", "ṃ"),
    ("w", "ŵ"),
    ("v", "ṿ"),
    ("j", "ĵ"),
];
/// Accents standing alone, as in text taken apart (`o` + U+0308).
const COMBINING: std::ops::RangeInclusive<char> = '\u{300}'..='\u{36f}';

pub(crate) fn folded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        if COMBINING.contains(&c) {
            continue;
        }
        let plain = (!c.is_ascii()).then(|| LETTERS.iter().find(|(_, of)| of.contains(c)));
        match plain.flatten() {
            Some((as_, _)) => out.push_str(as_),
            None => out.push(c),
        }
    }

    out
}

/// The words of a folded text: `Köln-Mülheim` is `koln`, `mulheim`.
/// Shared with klang's own search of names.
pub fn words(text: &str) -> Vec<String> {
    folded(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Folded, and once more with umlauts written out where it has any: `koln koeln`.
pub fn searched(text: &str) -> String {
    let small = text.to_lowercase();
    let spelled = small
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue");
    if spelled == small {
        return folded(&small);
    }

    format!("{} {}", folded(&small), folded(&spelled))
}

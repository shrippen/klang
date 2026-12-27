//! The name of a preset's content, the same on every system and Rust release.

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0100_0000_01b3;

/// Of a preset's text: FNV-1a 64 with CRLF taken as LF.
pub(crate) fn content(text: &[u8]) -> u64 {
    let mut hash = OFFSET;
    let mut bytes = text.iter().peekable();
    while let Some(&byte) = bytes.next() {
        if byte == b'\r' && bytes.peek() == Some(&&b'\n') {
            continue;
        }
        hash = (hash ^ u64::from(byte)).wrapping_mul(PRIME);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_fnv_1a_64() {
        assert_eq!(content(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(content(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(content(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn line_endings_do_not_count() {
        assert_eq!(content(b"a=1\r\nb=2\r\n"), content(b"a=1\nb=2\n"));
        assert_ne!(content(b"a=1\rb=2"), content(b"a=1\nb=2"));
        assert_ne!(content(b"a=1\r"), content(b"a=1"));
    }
}

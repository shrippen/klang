//! File names from a server's ids.

/// `id` as a file name. A server's id is no trusted name: everything but letters, digits
/// and `_-` becomes `%XX`, so `../x` cannot leave the folder, and two ids never share a
/// name (`%` is escaped too).
pub(crate) fn safe(id: &str) -> String {
    let mut name = String::with_capacity(id.len());
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' {
            name.push(char::from(byte));
            continue;
        }
        name.push_str(&format!("%{byte:02X}"));
    }
    name
}

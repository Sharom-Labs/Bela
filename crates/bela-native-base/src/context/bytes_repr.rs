//! Mechanical bytes quoting shared by adapters and Value rendering.
/// Python's bytes repr (not lossy UTF-8), shared by both adapters.
pub fn bytes_repr(bytes: &[u8]) -> String {
    let quote = if bytes.contains(&b'\'') && !bytes.contains(&b'"') {
        b'"'
    } else {
        b'\''
    };
    let mut result = String::from("b");
    result.push(quote as char);
    for &b in bytes {
        match b {
            b'\n' => result.push_str("\\n"),
            b'\r' => result.push_str("\\r"),
            b'\t' => result.push_str("\\t"),
            b'\\' => result.push_str("\\\\"),
            b if b == quote => {
                result.push('\\');
                result.push(b as char);
            }
            32..=126 => result.push(b as char),
            _ => {
                use std::fmt::Write;
                write!(&mut result, "\\x{b:02x}").unwrap();
            }
        }
    }
    result.push(quote as char);
    result
}

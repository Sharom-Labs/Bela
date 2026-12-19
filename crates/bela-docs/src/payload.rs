//! Read the immutable docstring snapshot emitted by `just gen-docstrings`.
use crate::table::Row;

fn word(bytes: &[u8]) -> usize {
    usize::try_from(u32::from_le_bytes(bytes[..4].try_into().unwrap())).unwrap()
}

pub(crate) fn read(data: &'static [u8]) -> Box<[Row]> {
    // NUL marks this file as data, followed by a little-endian row count.
    // Each row is key offset/length followed by doc offset/length, with
    // offsets relative to the UTF-8 data after the index.
    let count = word(&data[1..]);
    let (rows, data) = data[5..].split_at(count.checked_mul(16).unwrap());
    let text = std::str::from_utf8(data).expect("generated docstrings must be UTF-8");
    rows.chunks_exact(16)
        .map(|row| {
            let key = word(row);
            let key_len = word(&row[4..]);
            let doc = word(&row[8..]);
            let doc_len = word(&row[12..]);
            (
                &text[key..key + key_len],
                if doc_len == u32::MAX as usize {
                    None
                } else {
                    Some(&text[doc..doc + doc_len])
                },
            )
        })
        .collect()
}

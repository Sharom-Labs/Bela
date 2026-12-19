//! CPython printable classification, independent of the Rust toolchain's UCD.
#[path = "unicode_repr_data.rs"]
mod data;

fn contains(ranges: &[(u32, u32)], code: u32) -> bool {
    let i = ranges.partition_point(|&(_, end)| end < code);
    ranges.get(i).is_some_and(|&(start, _)| start <= code)
}
pub fn is_printable(c: char, minor: u8) -> bool {
    use data::*;
    let code = c as u32;
    if code < 0x80 {
        return (0x20..0x7f).contains(&code);
    }
    let older = if minor <= 12 {
        Some((DISABLED_15, ENABLED_15))
    } else if minor == 13 {
        Some((DISABLED_151, ENABLED_151))
    } else {
        None
    };
    if let Some((disabled, enabled)) = older {
        if contains(disabled, code) {
            return false;
        }
        if contains(enabled, code) {
            return true;
        }
    }
    !contains(NONPRINTING_16, code)
}

#[cfg(test)]
#[path = "unicode_repr/tests.rs"]
mod tests;

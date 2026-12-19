//! Shared sign-aware numeric alignment and grouping.
use super::integer_format_spec::Spec;
use crate::{Error, Result};

fn grouped_len(len: usize, group: Option<usize>) -> usize {
    len + group.map_or(0, |g| len.saturating_sub(1) / g)
}
pub(super) fn group_digits(digits: &str, group: Option<(usize, char)>) -> String {
    let Some((size, separator)) = group else {
        return digits.to_owned();
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i) % size == 0 {
            out.push(separator);
        }
        out.push(c);
    }
    out
}
pub(super) fn padded(head: &str, body: &str, s: &Spec) -> String {
    let pad = s
        .width
        .saturating_sub(head.chars().count() + body.chars().count());
    let fill = |count| std::iter::repeat_n(s.fill, count).collect::<String>();
    match s.align {
        '<' => format!("{head}{body}{}", fill(pad)),
        '^' => format!("{}{head}{body}{}", fill(pad / 2), fill(pad - pad / 2)),
        '=' => format!("{head}{}{body}", fill(pad)),
        _ => format!("{}{head}{body}", fill(pad)),
    }
}
pub(super) fn parts(
    head: &str,
    mut digits: String,
    tail: &str,
    s: &Spec,
    group: Option<(usize, char)>,
) -> Result<String> {
    if s.width > 1_000_000 {
        return Err(Error::Unsupported(
            "numeric formatting exceeds the native padding budget".into(),
        ));
    }
    if !digits.is_empty() && s.fill == '0' && s.align == '=' {
        let target = s.width.saturating_sub(head.len() + tail.len());
        let (mut low, mut high) = (digits.len(), digits.len().max(target));
        while low < high {
            let mid = low + (high - low) / 2;
            if grouped_len(mid, group.map(|g| g.0)) < target {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        digits = format!("{}{digits}", "0".repeat(low - digits.len()));
    }
    Ok(padded(
        head,
        &format!("{}{tail}", group_digits(&digits, group)),
        s,
    ))
}

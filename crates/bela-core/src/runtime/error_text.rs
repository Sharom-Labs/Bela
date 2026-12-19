//! Shared error-message formatting, independent of equation solving.

/// SymPy's `filldedent` of a one-paragraph message: `"\n"` and the words
/// filled to 70 columns.
pub fn filldedent(s: &str) -> String {
    let mut lines: Vec<String> = vec![];
    let mut cur = String::new();
    for w in s.split_whitespace() {
        let mut w = w.to_string();
        loop {
            let need = if cur.is_empty() {
                w.len()
            } else {
                cur.len() + 1 + w.len()
            };
            if need <= 70 {
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(&w);
                break;
            }
            if w.len() > 70 {
                // break_long_words
                let room = if cur.is_empty() {
                    70
                } else {
                    70 - cur.len() - 1
                };
                if room == 0 || (!cur.is_empty() && room < 1) {
                    lines.push(std::mem::take(&mut cur));
                    continue;
                }
                let (a, b) = w.split_at(room.min(w.len()));
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(a);
                lines.push(std::mem::take(&mut cur));
                w = b.to_string();
                continue;
            }
            lines.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    format!("\n{}", lines.join("\n"))
}

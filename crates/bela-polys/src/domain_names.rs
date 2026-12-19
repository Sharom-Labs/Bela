//! Domain names as SymPy's `domain=` option and `PolyMatrix`'s `ring=`
//! spell them (`'QQ[x,y]'`, `'GF(7)'`, `'RR_80'`, `'ZZ(x)'`, ...), parsed
//! as `Domain.preprocess`'s regular expressions match them. Generators stay
//! text: the caller sympifies them.

use num_bigint::BigInt;

const ALIASES: [(&str, &str); 11] = [
    ("Z", "ZZ"),
    ("ZZ", "ZZ"),
    ("Q", "QQ"),
    ("QQ", "QQ"),
    ("ZZ_I", "ZZ_I"),
    ("QQ_I", "QQ_I"),
    ("R", "RR"),
    ("RR", "RR"),
    ("C", "CC"),
    ("CC", "CC"),
    ("EX", "EX"),
];

/// A parsed domain name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainName {
    /// `FF(p)` / `GF(p)`.
    Finite(BigInt),
    /// A ground domain kind with no generators (`"ZZ"`, `"RR_80"`, ...).
    Ground(String),
    /// A polynomial ring (`"QQ[]"`) or fraction field (`"ZZ()"`) kind and
    /// its generators' text.
    Composite(String, Vec<String>),
}

fn alias(s: &str) -> Option<&'static str> {
    ALIASES.iter().find(|(k, _)| *k == s).map(|(_, v)| *v)
}

/// The text a Python `^...$` pattern sees: `$` also matches before one
/// final newline.
fn anchored(d: &str) -> &str {
    d.strip_suffix('\n').unwrap_or(d)
}

fn digits(s: &str) -> Option<&str> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}

/// `^(prefix)open(.+)close$` with `prefix` one of `prefixes`: the prefix
/// and the (greedy) inner text.
fn bracketed<'a>(
    d: &'a str,
    open: char,
    close: char,
    prefixes: &[&str],
) -> Option<(&'a str, &'a str)> {
    let d = anchored(d);
    let i = d.find(open)?;
    let (pre, rest) = (&d[..i], &d[i + open.len_utf8()..]);
    let inner = rest.strip_suffix(close)?;
    (prefixes.contains(&pre) && !inner.is_empty() && !inner.contains('\n')).then_some((pre, inner))
}

/// The domain a name such as `'QQ[x,y]'` names (spaces ignored), or the
/// `OptionError` message.
pub fn parse_domain_name(domain: &str) -> Result<DomainName, String> {
    let d = domain.replace(' ', "");
    if let Some((_, inner)) = bracketed(&d, '(', ')', &["FF", "GF"])
        && let Some(p) = digits(inner)
    {
        return Ok(DomainName::Finite(p.parse().unwrap_or_default()));
    }
    if let Some(a) = alias(&d) {
        return Ok(DomainName::Ground(a.into()));
    }
    if let Some((pre, prec)) = anchored(&d).split_once('_')
        && let Some(a) = ["R", "RR", "C", "CC"]
            .contains(&pre)
            .then(|| alias(pre))
            .flatten()
        && let Some(prec) = digits(prec)
    {
        let n: BigInt = prec.parse().unwrap_or_default();
        return Ok(DomainName::Ground(format!("{a}_{n}")));
    }
    let poly = ["Z", "ZZ", "Q", "QQ", "ZZ_I", "QQ_I", "R", "RR", "C", "CC"];
    let frac = ["Z", "ZZ", "Q", "QQ"];
    for (open, close, kind, prefixes) in [('[', ']', "[]", &poly[..]), ('(', ')', "()", &frac[..])]
    {
        if let Some((pre, inner)) = bracketed(&d, open, close, prefixes) {
            let gens = inner.split(',').map(String::from).collect();
            let a = alias(pre).unwrap_or(pre);
            return Ok(DomainName::Composite(format!("{a}{kind}"), gens));
        }
    }
    Err(format!(
        "expected a valid domain specification, got {domain}"
    ))
}

/// The generators of a ring name, split at its top-level commas.
pub fn split_gens(s: &str) -> Vec<String> {
    let (mut out, mut depth, mut cur) = (vec![], 0i64, String::new());
    for ch in s.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        if ch == ',' && depth == 0 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out
}

/// `(ground name, generators)` of a polynomial ring name `K[gens]`
/// (spaces ignored; the `[` is the one matching the final `]`), or `None`
/// when the name doesn't end in `]`.
pub fn split_ring_name(name: &str) -> Option<(String, Vec<String>)> {
    let name = name.replace(' ', "");
    if !name.ends_with(']') {
        return None;
    }
    let chars: Vec<char> = name.chars().collect();
    let (mut depth, mut k) = (0i64, 0);
    for (i, &ch) in chars.iter().enumerate().rev() {
        k = i;
        if ch == ']' {
            depth += 1;
        } else if ch == '[' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
    }
    let end = chars.len() - 1;
    let gens: String = if k + 1 < end {
        chars[k + 1..end].iter().collect()
    } else {
        String::new()
    };
    Some((chars[..k].iter().collect(), split_gens(&gens)))
}

#[cfg(test)]
#[path = "domain_names/tests.rs"]
mod tests;

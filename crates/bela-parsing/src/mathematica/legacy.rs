//! Deprecated Mathematica translator's templates and character-index policy.
use bela_core::{Error, Result};

pub const CORRESPONDENCES: [(&str, &str); 23] = [
    ("Sqrt[x]", "sqrt(x)"),
    ("Rational[x,y]", "Rational(x,y)"),
    ("Exp[x]", "exp(x)"),
    ("Log[x]", "log(x)"),
    ("Log[x,y]", "log(y,x)"),
    ("Log2[x]", "log(x,2)"),
    ("Log10[x]", "log(x,10)"),
    ("Mod[x,y]", "Mod(x,y)"),
    ("Max[*x]", "Max(*x)"),
    ("Min[*x]", "Min(*x)"),
    ("Pochhammer[x,y]", "rf(x,y)"),
    ("ArcTan[x,y]", "atan2(y,x)"),
    ("ExpIntegralEi[x]", "Ei(x)"),
    ("SinIntegral[x]", "Si(x)"),
    ("CosIntegral[x]", "Ci(x)"),
    ("AiryAi[x]", "airyai(x)"),
    ("AiryAiPrime[x]", "airyaiprime(x)"),
    ("AiryBi[x]", "airybi(x)"),
    ("AiryBiPrime[x]", "airybiprime(x)"),
    ("LogIntegral[x]", " li(x)"),
    ("PrimePi[x]", "primepi(x)"),
    ("Prime[x]", "prime(x)"),
    ("PrimeQ[x]", "isprime(x)"),
];
pub const WHITESPACE: &str = r"
                (?:(?<=[a-zA-Z\d])|(?<=\d\.))     # a letter or a number
                \s+                               # any number of whitespaces
                (?:(?=[a-zA-Z\d])|(?=\.\d))       # a letter or a number
                ";
pub const ADD_STAR_1: &str = r"
                (?:(?<=[])\d])|(?<=\d\.))       # ], ) or a number
                                                # ''
                (?=[(a-zA-Z])                   # ( or a single letter
                ";
pub const ADD_STAR_2: &str = r"
                (?<=[a-zA-Z])       # a letter
                \(                  # ( as a character
                (?=.)               # any characters
                ";
pub const PI: &str = r"
                (?:
                \A|(?<=[^a-zA-Z])
                )
                Pi                  # 'Pi' is 3.14159... in Mathematica
                (?=[^a-zA-Z])
                ";
pub const FM_PATTERN: &str = r"
                (?:
                \A|(?<=[^a-zA-Z])   # at the top or a non-letter
                )
                [A-Z][a-zA-Z\d]*    # Function
                (?=\[)              # [ as a character
                ";
pub const ARGS_PATTERN_TEMPLATE: &str = r"
                (?:
                \A|(?<=[^a-zA-Z])
                )
                {arguments}         # model argument like x, y,...
                (?=[^a-zA-Z])
                ";

pub fn class_templates() -> Vec<(String, String)> {
    let mut result = CORRESPONDENCES
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect::<Vec<_>>();
    for arc in ["", "Arc"] {
        for tri in ["Sin", "Cos", "Tan", "Cot", "Sec", "Csc"] {
            for h in ["", "h"] {
                let fm = format!("{arc}{tri}{h}[x]");
                let lower = tri.to_lowercase();
                let fs = if arc.is_empty() {
                    format!("{lower}{h}(x)")
                } else {
                    format!("a{lower}{h}(x)")
                };
                result.push((fm, fs));
            }
        }
    }
    result
}
pub fn check_input(s: &str) -> Result<()> {
    for (a, b) in [('[', ']'), ('{', '}'), ('(', ')')] {
        if s.matches(a).count() != s.matches(b).count() {
            return Err(Error::InvalidArgument(format!(
                "'{s}' function form is invalid."
            )));
        }
    }
    if s.contains('{') {
        return Err(Error::InvalidArgument(
            "Currently list is not supported.".into(),
        ));
    }
    Ok(())
}
#[derive(Debug)]
pub enum ArgumentError {
    Core(Error),
    UnboundIndex,
}
impl From<Error> for ArgumentError {
    fn from(error: Error) -> Self {
        Self::Core(error)
    }
}
/// `matched_end` is Python's character index, not a UTF-8 byte offset.
pub fn get_args(
    source: &str,
    matched_end: usize,
) -> std::result::Result<(Vec<String>, usize), ArgumentError> {
    let s: Vec<char> = source.chars().collect();
    let anc = matched_end + 1;
    let (mut square, mut curly) = (0usize, 0usize);
    let mut args = vec![];
    let mut cur = anc;
    let mut i = anc;
    let text =
        |a: usize, b: usize| -> String { s[a.min(s.len())..b.min(s.len())].iter().collect() };
    let mut last = None;
    while i < s.len() {
        let c = s[i];
        last = Some(i);
        if c == ',' && square == 0 && curly == 0 {
            args.push(text(cur, i));
            cur = i + 1;
        }
        if c == '{' {
            curly += 1;
        } else if c == '}' {
            curly = curly
                .checked_sub(1)
                .ok_or_else(|| Error::Index("pop from empty list".into()))?;
        }
        if c == '[' {
            square += 1;
        } else if c == ']' {
            if square > 0 {
                square -= 1;
            } else {
                args.push(text(cur, i));
                break;
            }
        }
        i += 1;
    }
    Ok((args, last.ok_or(ArgumentError::UnboundIndex)? + 1))
}

/// Portable verbose-pattern backend for the deprecated translator. A frontend
/// may retain its actual regex objects; no Python runtime is needed by C.
#[derive(Clone, Debug)]
pub struct RegexMatch {
    pub source: String,
    pub group: String,
    pub start: usize,
    pub end: usize,
}
fn regex(pattern: &str) -> std::result::Result<fancy_regex::Regex, String> {
    // Python's Unicode whitespace additionally includes the four information
    // separators, which Rust's Unicode White_Space property does not include.
    let pattern = pattern.replace(r"\s", r"(?:\s|[\x1c-\x1f])");
    fancy_regex::Regex::new(&format!("(?x){pattern}")).map_err(|error| error.to_string())
}
pub fn validate_pattern(pattern: &str) -> std::result::Result<(), String> {
    regex(pattern).map(|_| ())
}
pub fn regex_search(
    pattern: &str,
    source: &str,
) -> std::result::Result<Option<RegexMatch>, String> {
    Ok(regex(pattern)?
        .find(source)
        .map_err(|error| error.to_string())?
        .map(|matched| RegexMatch {
            source: source.into(),
            group: matched.as_str().into(),
            start: source[..matched.start()].chars().count(),
            end: source[..matched.end()].chars().count(),
        }))
}
pub fn regex_sub(
    pattern: &str,
    source: &str,
    replacement: &str,
) -> std::result::Result<String, String> {
    let regex = regex(pattern)?;
    let mut output = String::new();
    let mut end = 0;
    for matched in regex.find_iter(source) {
        let matched = matched.map_err(|error| error.to_string())?;
        output.push_str(&source[end..matched.start()]);
        output.push_str(replacement);
        end = matched.end();
    }
    output.push_str(&source[end..]);
    Ok(output)
}

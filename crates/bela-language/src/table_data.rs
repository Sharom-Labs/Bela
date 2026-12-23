//! The numeric, unquoted subset of Wolfram's whitespace Table format.
//!
//! This parser takes data, not a file name. It never runs expressions or
//! opens files; callers own any I/O and must opt in to this strict subset.
use num_bigint::BigInt;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_FIELD_BYTES: usize = 4096;
const MAX_FIELDS: usize = 200_000;
const MAX_ROWS: usize = 200_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Number {
    Integer(BigInt),
    Real(f64),
}

fn field(s: &str) -> Option<Number> {
    if s.len() > MAX_FIELD_BYTES {
        return None;
    }
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return s.parse().ok().map(Number::Integer);
    }
    if !s.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
        return None;
    }
    let value = s.parse::<f64>().ok().filter(|f| f.is_finite())?;
    // A decimal literal that underflows would otherwise be value-changing.
    // Preserve the sign of actual zero, including machine negative zero.
    if value == 0.0
        && s.bytes()
            .take_while(|b| !matches!(b, b'e' | b'E'))
            .any(|b| matches!(b, b'1'..=b'9'))
    {
        return None;
    }
    Some(Number::Real(value))
}

/// Parse finite integers and machine decimal values, separated by spaces or
/// tabs. Preserve row shape, including interior empty rows. Non-numeric
/// fields and out-of-range machine numbers are explicit errors.
pub fn parse_numeric_table(source: &str) -> Result<Vec<Vec<Number>>, String> {
    if source.len() > MAX_BYTES {
        return Err("numeric table byte limit".into());
    }
    let mut fields = 0;
    let mut table = Vec::new();
    for (line, text) in source.lines().enumerate() {
        if line >= MAX_ROWS {
            return Err("numeric table row limit".into());
        }
        let mut row = Vec::new();
        for (column, token) in text
            .split([' ', '\t'])
            .filter(|s| !s.is_empty())
            .enumerate()
        {
            fields += 1;
            if fields > MAX_FIELDS {
                return Err("numeric table field limit".into());
            }
            let number = field(token).ok_or_else(|| {
                format!(
                    "unsupported numeric table field at row {}, column {}",
                    line + 1,
                    column + 1
                )
            })?;
            row.push(number);
        }
        table.push(row);
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integer(s: &str) -> Number {
        Number::Integer(s.parse().unwrap())
    }

    #[test]
    fn preserves_rows_and_exact_integer_values() {
        assert_eq!(
            parse_numeric_table("+9007199254740993\t-7\r\n  \t\r\n .5  1e3 -0.0\r\n").unwrap(),
            [
                vec![integer("9007199254740993"), integer("-7")],
                vec![],
                vec![Number::Real(0.5), Number::Real(1000.0), Number::Real(-0.0)],
            ]
        );
        let parsed = parse_numeric_table("-0.0").unwrap();
        assert!(matches!(parsed[0][0], Number::Real(f) if f.is_sign_negative()));
        assert!(parse_numeric_table("").unwrap().is_empty());
    }

    #[test]
    fn rejects_unsupported_fields_without_exposing_input() {
        for token in [
            "\"word\"", "NaN", "1e9999", "1e-9999", "1,0", "100`30", "(*tag*)",
        ] {
            assert_eq!(
                parse_numeric_table(&format!("1\n2 {token}")).unwrap_err(),
                "unsupported numeric table field at row 2, column 2"
            );
        }
    }
}

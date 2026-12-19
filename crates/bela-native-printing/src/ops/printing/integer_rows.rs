//! The result of a rectangular integer solve is a list of tuples. Write
//! these directly into the final string rather than materializing a second
//! object tree and allocating a string for each tuple and integer.

use std::fmt::Write as _;

use bela_core::display::StrSettings;
use bela_core::number::{Integer, Number};

use crate::value::Value;

pub(super) fn format(value: &Value, settings: &StrSettings) -> Option<String> {
    let Value::List(rows) = value else {
        return None;
    };
    // Validate before allocating output. A late noninteger in a large
    // container must not pay for both printers.
    if !rows.iter().all(|row| {
        matches!(row, Value::Tuple(columns) if columns.iter().all(|v| integer(v, settings).is_some()))
    }) {
        return None;
    }
    let mut text = String::new();
    text.push('[');
    for (row_index, row) in rows.iter().enumerate() {
        let Value::Tuple(columns) = row else {
            unreachable!("row shape was checked")
        };
        if row_index != 0 {
            text.push_str(", ");
        }
        text.push('(');
        for (column, value) in columns.iter().enumerate() {
            if column != 0 {
                text.push_str(", ");
            }
            let (n, wrap) = integer(value, settings).expect("integer row was checked");
            if wrap {
                text.push_str("S(");
            }
            write!(text, "{n}").expect("writing to a String cannot fail");
            if wrap {
                text.push(')');
            }
        }
        if columns.len() == 1 {
            text.push(',');
        }
        text.push(')');
    }
    text.push(']');
    Some(text)
}

fn integer(value: &Value, settings: &StrSettings) -> Option<(i64, bool)> {
    match value {
        Value::Int(Integer::Small(n)) => Some((*n, false)),
        Value::Expr(expr) => match expr.as_number() {
            Some(Number::Integer(Integer::Small(n))) => Some((*n, settings.sympy_integers)),
            _ => None,
        },
        _ => None,
    }
}

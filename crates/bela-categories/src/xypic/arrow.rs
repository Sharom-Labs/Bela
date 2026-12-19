//! The Xy-pic description of one arrow (SymPy's `ArrowStringDescription`).

use crate::{Error, Result};

/// What an `\ar` command needs: the curving, looping and direction of the
/// arrow, its style, and the position and text of its label. Arrow
/// formatters may change any of it before it is printed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArrowString {
    pub unit: String,
    /// `"^"`, `"_"` or `""`.
    pub curving: String,
    /// `None` where SymPy has `""` (only read when curving).
    pub curving_amount: Option<i64>,
    pub looping_start: String,
    pub looping_end: String,
    pub horizontal_direction: String,
    pub vertical_direction: String,
    pub label_position: String,
    pub label: String,
    pub label_displacement: String,
    pub arrow_style: String,
    /// The label position was fixed while placing a curved arrow and may
    /// not change.
    pub forced_label_position: bool,
}

impl ArrowString {
    /// SymPy's constructor arguments, in its order.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        unit: &str,
        curving: &str,
        curving_amount: Option<i64>,
        looping_start: &str,
        looping_end: &str,
        horizontal_direction: &str,
        vertical_direction: &str,
        label_position: &str,
        label: &str,
    ) -> ArrowString {
        ArrowString {
            unit: unit.into(),
            curving: curving.into(),
            curving_amount,
            looping_start: looping_start.into(),
            looping_end: looping_end.into(),
            horizontal_direction: horizontal_direction.into(),
            vertical_direction: vertical_direction.into(),
            label_position: label_position.into(),
            label: label.into(),
            ..ArrowString::default()
        }
    }

    /// The `\ar` command.
    pub fn render(&self) -> Result<String> {
        let mut s = String::from("\\ar");
        if !self.curving.is_empty() {
            let amount = self.curving_amount.ok_or_else(|| {
                Error::InvalidArgument("invalid literal for int() with base 10: ''".into())
            })?;
            s += &format!("@/{}{}{}/", self.curving, amount, self.unit);
        }
        if !self.looping_start.is_empty() && !self.looping_end.is_empty() {
            s += &format!("@({},{})", self.looping_start, self.looping_end);
        }
        if !self.arrow_style.is_empty() {
            s += &format!("@{}", self.arrow_style);
        }
        s += &format!(
            "[{}{}]{}{}{{{}}}",
            self.horizontal_direction,
            self.vertical_direction,
            self.label_position,
            self.label_displacement,
            self.label
        );
        Ok(s)
    }
}

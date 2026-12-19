//! Parameter sequence checks during structural Meijer G reconstruction.
use super::is_tuple_arg;
use crate::{Error, Expr, Node, Result};

/// Source meijerg.__new__ calls len on each outer parameter group and
/// iterates each inner group. Ordinary scalar Basic nodes have neither
/// protocol; do not bypass these failures when rebuilding after subs.
pub(crate) fn validate_meijerg_sequences(args: &[Expr]) -> Result<()> {
    fn scalar(e: &Expr) -> bool {
        matches!(
            e.node(),
            Node::Number(_)
                | Node::Special(_)
                | Node::Symbol(_)
                | Node::Add(_)
                | Node::Mul(_)
                | Node::Pow(_)
                | Node::Func(_, _)
                | Node::Apply(_, _)
                | Node::Str(_)
        )
    }
    for group in args.iter().take(2) {
        if scalar(group) {
            return Err(Error::Type(format!(
                "object of type '{}' has no len()",
                crate::order::class_name(group)
            )));
        }
        if is_tuple_arg(group) {
            if group.args().len() != 2 {
                return Err(Error::Type("wrong argument".into()));
            }
            for part in group.args() {
                if scalar(part) {
                    return Err(Error::Type(format!(
                        "'{}' object is not iterable",
                        crate::order::class_name(part)
                    )));
                }
            }
        }
    }
    Ok(())
}

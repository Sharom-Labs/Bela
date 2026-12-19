//! Relational and logic classes by SymPy class name, as their
//! constructors build them: `logic_new("And", [x, y], true)`.

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr};

/// The relational or logic class `name` (`"Equality"`, `"And"`, ...).
pub fn logic_kind(name: &str) -> Option<Compound> {
    use Compound as K;
    Some(match name {
        "Equality" => K::Equality,
        "Unequality" => K::Unequality,
        "StrictLessThan" => K::StrictLessThan,
        "LessThan" => K::LessThan,
        "StrictGreaterThan" => K::StrictGreaterThan,
        "GreaterThan" => K::GreaterThan,
        "And" => K::And,
        "Or" => K::Or,
        "Not" => K::Not,
        "Xor" => K::Xor,
        "Implies" => K::Implies,
        "Equivalent" => K::Equivalent,
        "ITE" => K::ITE,
        "Nand" => K::Nand,
        "Nor" => K::Nor,
        "Xnor" => K::Xnor,
        _ => return None,
    })
}

impl Context {
    /// The relational or logic function `name(*args)` (a class
    /// [`logic_kind`] knows), evaluated as its SymPy class does or built as
    /// given.
    pub fn logic_new(&self, name: &str, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        use Compound as K;
        let k = logic_kind(name)
            .ok_or_else(|| Error::InvalidArgument(format!("unknown logic class {name}")))?;
        let arity = |n: usize| {
            if args.len() == n {
                Ok(())
            } else {
                Err(Error::Type(format!(
                    "{name} takes {n} argument{} ({} given)",
                    if n == 1 { "" } else { "s" },
                    args.len()
                )))
            }
        };
        if !evaluate {
            if k.is_relational() {
                arity(2)?;
            }
            return self.logic_unevaluated(k, args);
        }
        match k {
            k if k.is_relational() => {
                arity(2)?;
                self.relational(k, &args[0], &args[1])
            }
            K::And => self.and_or(true, args),
            K::Or => self.and_or(false, args),
            K::Not => {
                arity(1)?;
                self.not(&args[0])
            }
            K::Xor => self.xor(args),
            K::Implies => {
                if args.len() != 2 {
                    return Err(Error::InvalidArgument(format!(
                        "{} operand(s) used for an Implies (pairs are required)",
                        args.len()
                    )));
                }
                self.implies(&args[0], &args[1])
            }
            K::ITE => {
                arity(3)?;
                self.ite(&args[0], &args[1], &args[2])
            }
            K::Nand | K::Nor | K::Xnor => self.logic_rebuild_pub(k, args),
            _ => self.equivalent(args),
        }
    }
}

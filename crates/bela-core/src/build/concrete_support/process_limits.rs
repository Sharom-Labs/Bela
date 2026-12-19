//! SymPy's `_process_limits` for integrals and sums given by the caller
//! (the by-name API and the Fourier series), shared by the kernel.

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};

/// A `Tuple`'s items, or the expression alone.
fn items(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Compound(Compound::Tuple, a) => a.to_vec(),
        _ => vec![e.clone()],
    }
}

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

impl Context {
    /// The limits of an integral or sum, as `process_limits` normalizes
    /// the plain forms: a symbol `x` is `(x,)`.
    pub fn api_limits(&self, f: &Expr, limits: &[Expr]) -> Result<Vec<Expr>> {
        if limits.is_empty() {
            let free = self.free_symbols(f);
            if free.len() != 1 {
                return Err(Error::InvalidArgument(format!(
                    "specify dummy variables for {f}"
                )));
            }
            let x = free.into_iter().next().expect("one symbol");
            return Ok(vec![self.tuple(&[x])?]);
        }
        // SymPy's `_process_limits`: each limit is a variable (a Symbol,
        // an Idx or anything with `_diff_wrt`) or a sequence starting with
        // one; a relational (an Integral's) is left to the constructor.
        let invalid = || {
            let parts: Vec<String> = limits.iter().map(crate::display::to_str).collect();
            let tail = if parts.len() == 1 { "," } else { "" };
            Error::InvalidArgument(format!(
                "Invalid limits given: ({}{tail})",
                parts.join(", ")
            ))
        };
        let variable = |e: &Expr| -> Result<bool> {
            Ok(self.diff_wrt(e)?
                || matches!(
                    crate::indexed::kind(e),
                    Some(crate::indexed::Kind::Idx | crate::indexed::Kind::Indexed)
                ))
        };
        for l in limits {
            if is_tuple(l) {
                match items(l).first() {
                    // `V[0]` of an empty limit.
                    None => return Err(Error::Index("list index out of range".into())),
                    Some(v) if !variable(v)? => return Err(invalid()),
                    Some(_) => {}
                }
            } else if !variable(l)?
                && !matches!(l.node(), Node::Compound(k, _) if k.is_relational())
                && !crate::build::logic::is_boolean(l)
            {
                return Err(invalid());
            }
        }
        limits
            .iter()
            .map(|l| {
                let v = items(l);
                if !is_tuple(l) {
                    return self.tuple(&v);
                }
                match v.len() {
                    1 | 3 => Ok(l.clone()),
                    _ => Err(Error::Unsupported(format!("the limit {l}"))),
                }
            })
            .collect()
    }
}

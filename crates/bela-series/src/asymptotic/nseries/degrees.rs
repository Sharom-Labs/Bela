use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesDegreesContextInternal {
    /// `max_degree(e, x)` of `Mul._eval_nseries`.
    fn max_degree(&self, e: &Expr, x: &Expr) -> Result<Expr>;
}

impl AsymptoticNseriesDegreesContextInternal for crate::Context {
    fn max_degree(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        if e == x {
            return Ok(self.one());
        }
        Ok(match e.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => self.zero(),
            Node::Add(_) => {
                let mut best: Option<Expr> = None;
                for a in sympy_args(e) {
                    let d = self.max_degree(&a, x)?;
                    best = Some(match best {
                        None => d,
                        Some(b) => {
                            if self.py_gt(&d, &b)? {
                                d
                            } else {
                                b
                            }
                        }
                    });
                }
                best.unwrap_or_else(|| self.zero())
            }
            Node::Mul(_) => {
                let ds = sympy_args(e)
                    .iter()
                    .map(|a| self.max_degree(a, x))
                    .collect::<Result<Vec<_>>>()?;
                self.add_r(ds)?
            }
            Node::Pow([b, ex]) => self.mul_r(vec![self.max_degree(b, x)?, ex.clone()])?,
            _ => self.zero(),
        })
    }
}

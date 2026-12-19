use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplifyInversesContext {
    /// `inversecombine(expr)`: `f(g(x))` to `x` for inverse functions.
    fn inversecombine(&self, e: &Expr) -> Result<Expr>;
}

impl SimplifyInversesContext for crate::Context {
    fn inversecombine(&self, e: &Expr) -> Result<Expr> {
        use Func::*;
        self.bu(e, &mut |rv| {
            // A user function whose class defines `inverse`.
            if let Node::Apply(h, a) = rv.node() {
                if let Some(inv) = h.def().and_then(|d| d.inverse_class(rv)) {
                    if a.len() == 1 && a[0].args().len() == 1 {
                        let hit = match (&inv, a[0].node()) {
                            (crate::function::Inverse::Head(ih), Node::Apply(g, _)) => ih == g,
                            (crate::function::Inverse::Func(f), Node::Func(g, _)) => f == g,
                            _ => false,
                        };
                        if hit {
                            return Ok(a[0].args()[0].clone());
                        }
                    }
                }
                return Ok(rv.clone());
            }
            // exp(log(x)) as a power of E (exp_is_pow)
            if let Node::Pow([b, x]) = rv.node()
                && matches!(b.node(), Node::Special(Special::E))
            {
                if let Node::Func(Log, l) = x.node()
                    && l.len() == 1
                {
                    return Ok(l[0].clone());
                }
                return Ok(rv.clone());
            }
            if let Node::Func(f, a) = rv.node() {
                if *f == Log {
                    if let Node::Func(Exp, b) = a[0].node() {
                        return Ok(b[0].clone());
                    }
                    if let Node::Pow([b, x]) = a[0].node()
                        && matches!(b.node(), Node::Special(Special::E))
                    {
                        return Ok(x.clone());
                    }
                    return Ok(rv.clone());
                }
                let inv = match f {
                    Tan => Atan,
                    Asin => Sin,
                    Acos => Cos,
                    Atan => Tan,
                    Sinh => Asinh,
                    Tanh => Atanh,
                    Exp => Log,
                    Asinh => Sinh,
                    Acosh => Cosh,
                    Atanh => Tanh,
                    Cot => Acot,
                    Coth => Acoth,
                    Acot => Cot,
                    Acoth => Coth,
                    Asec => Sec,
                    Acsc => Csc,
                    Asech => Sech,
                    Acsch => Csch,
                    Conjugate if a.len() == 1 && a[0].args().len() == 1 => {
                        return Err(unsupported("inversecombine of conjugate"));
                    }
                    _ => return Ok(rv.clone()),
                };
                if a.len() == 1 && a[0].args().len() == 1 {
                    if let Node::Func(g, b) = a[0].node() {
                        if *g == inv {
                            return Ok(b[0].clone());
                        }
                    }
                }
            }
            Ok(rv.clone())
        })
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_14.rs"));

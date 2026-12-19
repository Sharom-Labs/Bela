use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplifyNormalizationContext {
    /// `collect_abs(expr)`.
    fn collect_abs(&self, e: &Expr) -> Expr;
}

impl SimplifyNormalizationContext for crate::Context {
    fn collect_abs(&self, e: &Expr) -> Expr {
        let step = |c: &Context, m: &Expr| -> Expr {
            // `mul.args_cnc()`: a negative coefficient splits off -1.
            let (cargs, nc) = c.args_cnc_split(m);
            let (mut a, mut o) = (vec![], vec![]);
            for i in cargs {
                match i.node() {
                    Node::Func(Func::Abs, x) => a.push(x[0].clone()),
                    Node::Pow([b, x])
                        if matches!(b.node(), Node::Func(Func::Abs, _))
                            && facts(x).real() == Some(true) =>
                    {
                        a.push(c.pow_(&b.args()[0], x));
                    }
                    _ => o.push(i),
                }
            }
            let neg_pow = a.iter().any(
                |i| matches!(i.node(), Node::Pow([_, x]) if facts(x).negative() == Some(true)),
            );
            if a.len() < 2 && !neg_pow {
                return m.clone();
            }
            let absarg = c.mul_(a);
            let big_a = c.func_(Func::Abs, vec![absarg.clone()]);
            let has_abs = post_order(std::slice::from_ref(&big_a))
                .iter()
                .any(|n| matches!(n.node(), Node::Func(Func::Abs, _)));
            let mut args = vec![big_a.clone()];
            args.extend(o);
            if !has_abs {
                args.extend(nc);
                return c.mul_(args);
            }
            if !matches!(big_a.node(), Node::Func(Func::Abs, _)) {
                args[0] = c.intern(Node::Func(Func::Abs, vec![absarg].into()));
            }
            // `_mulsort(args)` (`Basic.compare`), the noncommutative
            // factors last, then `Mul._from_args`: the numbers stay apart
            // (`(1/2, -1, ...)`), as do the terms they make.
            args.sort_by(crate::order::compare);
            args.extend(nc);
            c.ordered_assoc(args, Node::Mul, 1)
        };
        let first = self
            .replace_bottom_up(e, &mut |x| {
                Ok(matches!(x.node(), Node::Mul(_)).then(|| step(self, x)))
            })
            // Only the recursion limit fails (the error is deferred).
            .unwrap_or_else(|_| e.clone());
        self.replace_bottom_up(&first, &mut |x| {
            Ok(matches!(x.node(), Node::Pow(_)).then(|| step(self, x)))
        })
        .unwrap_or_else(|_| first.clone())
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_13.rs"));

//! `TensorProduct` (`tensorproduct.py`) and the custom `expand` hints of
//! the quantum classes (`tensorproduct`, `commutator`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QRole, info, is};
use crate::Hints;
use crate::opaque::OpaqueClass;
use crate::order::{args_cnc, sympy_args};
use crate::{Context, Expr, Node, Result};

fn mul_from_args(c: &Context, args: Vec<Expr>) -> Expr {
    match args.len() {
        0 => c.one(),
        1 => args.into_iter().next().unwrap(),
        _ => c.ordered_assoc(args, Node::Mul, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assume::Fact;

    #[test]
    fn none_argument_attribute_error_is_owned_by_engine() {
        use crate::opaque::{ClassSpec, OpaqueDef, OpaqueKind};
        struct HeldNone;
        impl OpaqueDef for HeldNone {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn is_none(&self, _: &Expr) -> bool {
                true
            }
        }
        let class = OpaqueClass::new(
            ClassSpec {
                name: "held_value".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Basic,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: 0,
            },
            Box::new(HeldNone),
        )
        .unwrap();
        let ctx = Context::new();
        let none = ctx.opaque(&class, &[]).unwrap();
        assert!(matches!(
            ctx.tensor_product_new(&class, vec![none, ctx.one()]),
            Err(crate::Error::Attribute(message))
                if message == "'NoneType' object has no attribute 'args_cnc'"
        ));
    }

    #[test]
    fn from_args_keeps_commutative_factors_after_noncommutative_prefix() {
        let ctx = Context::new();
        let u = ctx.symbol_with("u", &[(Fact::Commutative, false)]).unwrap();
        let scalar = ctx.symbol("s");
        let args = vec![u, scalar];
        let m = mul_from_args(&ctx, args.clone());
        assert_eq!(sympy_args(&m), args);
        let (cp, nc) = args_cnc(&m);
        assert!(cp.is_empty());
        assert_eq!(nc, args);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumTensorproductContext {
    /// `TensorProduct._eval_expand_tensorproduct()`.
    fn tensor_product_expand(&self, e: &Expr) -> Result<Expr>;
    /// `e.expand(**hints)` with the quantum hints `commutator` and
    /// `tensorproduct` among SymPy's standard ones, in SymPy's order: by
    /// name, with `mul` right after `multinomial`, then `multinomial`, `mul`
    /// and `log` again until nothing changes.
    fn q_expand(&self, e: &Expr, h: &Hints, commutator: bool, tensorproduct: bool) -> Result<Expr>;
}

impl QuantumTensorproductContext for crate::Context {
    fn tensor_product_expand(&self, e: &Expr) -> Result<Expr> {
        let Node::Opaque(class, args) = e.node() else {
            return Ok(e.clone());
        };
        let mut add_args = vec![];
        for (i, a) in args.iter().enumerate() {
            if matches!(a.node(), Node::Add(_)) {
                for aa in sympy_args(a) {
                    let mut new = args[..i].to_vec();
                    new.push(aa);
                    new.extend(args[i + 1..].iter().cloned());
                    let tp = self.tensor_product_new(class, new)?;
                    let (c, mut nc) = args_cnc(&tp);
                    if nc.len() == 1 && is(&nc[0], QRole::TensorProduct) {
                        nc = vec![self.tensor_product_expand(&nc[0])?];
                    }
                    add_args.push(self.mul_(vec![self.mul_(c), self.mul_(nc)]));
                }
                break;
            }
        }
        if add_args.is_empty() {
            Ok(e.clone())
        } else {
            Ok(self.add_(add_args))
        }
    }
    fn q_expand(&self, e: &Expr, h: &Hints, commutator: bool, tensorproduct: bool) -> Result<Expr> {
        if !commutator && !tensorproduct {
            return self.expand_hints(e, h);
        }
        let custom: Vec<&str> = [(commutator, "commutator"), (tensorproduct, "tensorproduct")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect();
        self.expand_hints_custom(e, h, &custom, &mut |name, x| {
            Ok(self.q_expand_hint(x, name)?.0)
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumTensorproductContextInternal {
    /// `TensorProduct(*args)` (of expressions; matrices are the bindings').
    fn tensor_product_new(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr>;
    /// `Expr._expand_hint(e, '_eval_expand_<hint>', deep=True)` for a
    /// quantum hint.
    fn q_expand_hint(&self, e: &Expr, hint: &str) -> Result<(Expr, bool)>;
    /// `e.expand(<hint>=True)` with only the given quantum hints on top of
    /// the defaults.
    fn q_expand_hints(&self, e: &Expr, hints: &[&str]) -> Result<Expr>;
}

impl QuantumTensorproductContextInternal for crate::Context {
    fn tensor_product_new(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr> {
        if args.is_empty() {
            return Err(crate::Error::Index("tuple index out of range".into()));
        }
        if args.first().is_some_and(super::represent::is_dense_matrix) {
            return self.matrix_tensor_product(&args);
        }
        let mut c_part = vec![];
        let mut nc_parts = vec![];
        for a in &args {
            if crate::opaque::is_none(a) {
                return Err(crate::Error::Attribute(
                    "'NoneType' object has no attribute 'args_cnc'".into(),
                ));
            }
            let (cp, ncp) = args_cnc(a);
            c_part.extend(cp);
            nc_parts.push(mul_from_args(self, ncp));
        }
        let c = self.mul_(c_part);
        match nc_parts.len() {
            0 => Ok(c),
            1 => {
                let part = nc_parts.pop().unwrap();
                // Source multiplies by c with Python operators: exact One
                // returns part itself, including its deliberately raw order.
                if c == self.one() {
                    Ok(part)
                } else {
                    Ok(self.mul_(vec![c, part]))
                }
            }
            _ => {
                let tp = self.q_raw(class, nc_parts)?;
                Ok(self.mul_(vec![c, tp]))
            }
        }
    }
    fn q_expand_hint(&self, e: &Expr, hint: &str) -> Result<(Expr, bool)> {
        let mut hit = false;
        let mut expr = e.clone();
        if !e.args().is_empty() {
            let mut sargs = vec![];
            for a in e.args() {
                let (x, h) = self.q_expand_hint(a, hint)?;
                hit |= h;
                sargs.push(x);
            }
            if hit {
                expr = self.rebuild(e.node(), sargs)?;
            }
        }
        let new = match (info(&expr).map(|i| i.role()), hint) {
            (Some(_), "tensorproduct") if is(&expr, QRole::TensorProduct) => {
                Some(self.tensor_product_expand(&expr)?)
            }
            (Some(_), "commutator") if is(&expr, QRole::Commutator) => {
                Some(self.commutator_expand(&expr)?)
            }
            _ => None,
        };
        if let Some(n) = new
            && n != expr
        {
            return Ok((n, true));
        }
        Ok((expr, hit))
    }
    fn q_expand_hints(&self, e: &Expr, hints: &[&str]) -> Result<Expr> {
        let h = Hints {
            deep: true,
            power_base: true,
            power_exp: true,
            mul: true,
            log: true,
            multinomial: true,
            basic: true,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        self.q_expand(
            e,
            &h,
            hints.contains(&"commutator"),
            hints.contains(&"tensorproduct"),
        )
    }
}

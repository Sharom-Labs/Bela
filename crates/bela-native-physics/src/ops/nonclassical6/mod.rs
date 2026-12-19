//! Closed nonclassical physics formulas over existing engine kernels.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use std::sync::OnceLock;
use bela_core::Error;

fn formula(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = |i| a.expr(c, i);
    Ok(Value::Expr(match a.op.name {
        "evaluate_pauli_product" => c.core.evaluate_pauli_product(&e(0)?)?,
        "dot_rot_grad_Ynm" => {
            c.core
                .dot_rot_grad_ynm(&[e(0)?, e(1)?, e(2)?, e(3)?, e(4)?, e(5)?])?
        }
        _ => unreachable!(),
    }))
}
macro_rules! formulas {
    ($($id:ident, $name:literal, $module:literal, [$($arg:literal),*];)*) => {$(
        pub static $id: Op = Op::function($name, concat!("sympy.physics.", $module, ".", $name),
            &[$(pos($arg, Ty::Expr)),*], Ty::Any, formula);
    )*};
}
formulas! {
    PAULI, "evaluate_pauli_product", "paulialgebra", ["arg"];
    GRAD, "dot_rot_grad_Ynm", "wigner", ["j","p","l","m","theta","phi"];
}

// Function-class ordering is class metadata, needed while the Python shell
// registers its opaque class (before descriptors can be installed on it).
pub static WIGNER_CLASS_KEY: Op = Op::function(
    "_wigner_class_key",
    "sympy_bela.physics.wigner._wigner_class_key",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        let (name, order) = match a.value(0) {
            Value::Class(name) => (Value::str(name.rsplit('.').next().unwrap_or(&name)), 0),
            value => {
                let nargs = c.host.get_attr(&value, "nargs")?;
                let order = if c.host.type_name(&nargs) == "Naturals0" {
                    0
                } else {
                    10000
                };
                (c.host.get_attr(&value, "__name__")?, order)
            }
        };
        Ok(Value::Tuple(vec![Value::int(4), Value::int(order), name]))
    },
);

// Symbol subclasses are already engine values. This private fixture constructor
// gives native clients the Pauli class metadata without a Python class object;
// Python's public constructor and its class identity are unchanged.
pub static PAULI_NEW: Op = Op::function(
    "_pauli_new",
    "sympy_bela.physics.paulialgebra._pauli_new",
    &[pos("i", Ty::Any), opt("label", Ty::Str, Lit::Str("sigma"))],
    Ty::Any,
    |c, a| {
        use bela_core::assume::Fact;
        use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind};
        struct Pauli;
        impl OpaqueDef for Pauli {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
        }
        static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
        let class = CLASS.get_or_init(|| {
            OpaqueClass::new(
                ClassSpec {
                    name: "Pauli".into(),
                    class_key: (2, 0),
                    kind: OpaqueKind::AtomicExpr,
                    precedence: None,
                    given: vec![(Fact::Commutative, false), (Fact::Hermitian, true)],
                    fact_hooks: 0,
                    hooks: 0,
                },
                Box::new(Pauli),
            )
            .expect("consistent Pauli assumptions")
        });
        let i = c.index(&a.value(0), "i")?;
        if !(1..=3).contains(&i) {
            return Err(Error::Index("Invalid Pauli index".into()).into());
        }
        let Value::Str(label) = a.value(1) else {
            unreachable!("bound string")
        };
        Ok(Value::Expr(c.core.symbol_subclass(
            &format!("{label}{i}"),
            &[],
            class,
        )?))
    },
);

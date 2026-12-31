//! Simplification policies formerly private to bela-py.
use super::slim_ca1_support::*;
use crate::op::{Op, Ty, pos, varargs};
use crate::raw_ops;
use crate::{Args, Arith, Ctx, Result, Value};

fn algebraic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let measure = a.value(1);
    let ratio = a.value(2);
    let minpoly = module(c, "sympy.polys", "minpoly")?;
    let crootof = module(c, "sympy.polys.rootoftools", "CRootOf")?;
    let root = get(c, &object, "root")?;
    let roots = method(c, &get(c, &object, "minpoly")?, "all_roots", vec![])?;
    let iterator = c.host.iterator(&roots)?;
    while let Some(r) = c.host.next_item(&iterator)? {
        if c.host.same_object(&get(c, &r, "func")?, &crootof) {
            continue;
        }
        let difference = raw_ops::binary(c, Arith::Sub, &root, &r)?;
        let polynomial = call(c, &minpoly, vec![difference])?;
        if c.host.truthy(&get(c, &polynomial, "is_Symbol")?)? {
            let left = call(c, &measure, vec![r.clone()])?;
            let measured = call(c, &measure, vec![root.clone()])?;
            let right = raw_ops::binary(c, Arith::Mul, &ratio, &measured)?;
            if c.host.truthy(&c.host.rich_compare("<", &left, &right)?)? {
                return call(c, &c.host.class_of(&object)?, vec![r]);
            }
        }
    }
    Ok(object)
}
fn subsets(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::List(
        bela_simplify::slim_ca1::subsets(unsigned(c, &a.value(0), "n")?)
            .into_iter()
            .map(|row| Value::List(row.into_iter().map(Value::int).collect()))
            .collect(),
    ))
}
fn split_gcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let gcd = module(c, "sympy._sympy_bela.polys.polytools", "gcd")?;
    let tuple_args = Value::Tuple(a.varargs.clone());
    let mut g = item(c, &tuple_args, 0)?;
    let b1 = list(c, vec![g.clone()])?;
    let b2 = list(c, vec![])?;
    for x in a.varargs.iter().skip(1) {
        let g1 = call(c, &gcd, vec![g.clone(), x.clone()])?;
        if c.host.eq(&g1, &Value::int(1))? {
            method(c, &b2, "append", vec![x.clone()])?;
        } else {
            g = g1;
            method(c, &b1, "append", vec![x.clone()])?;
        }
    }
    Ok(Value::Tuple(vec![g, b1, b2]))
}
fn sqrt_match(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = c.sympify_expr(&a.value(0))?;
    Ok(values(c.core.sqrt_match(&p)?))
}
fn sqrt_numeric(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = (0..4)
        .map(|i| c.sympify_expr(&a.value(i)))
        .collect::<Result<Vec<_>>>()?;
    Ok(c.core
        .sqrt_numeric_denest(&x[0], &x[1], &x[2], &x[3])
        .map_or(Value::None, Value::Expr))
}
pub static ALGEBRAIC: Op = Op::function(
    "slim_ca1_algebraic_simplify",
    "sympy_bela._runtime.slim_ca1_algebraic_simplify",
    &[
        pos("a", Ty::Any),
        pos("measure", Ty::Any),
        pos("ratio", Ty::Any),
    ],
    Ty::Any,
    algebraic,
)
.borrow_objects();
pub static SUBSETS: Op = Op::function(
    "slim_ca1_subsets",
    "sympy_bela._runtime.slim_ca1_subsets",
    &[pos("n", Ty::Any)],
    Ty::Any,
    subsets,
);
pub static SPLIT_GCD: Op = Op::function(
    "slim_ca1_split_gcd",
    "sympy_bela._runtime.slim_ca1_split_gcd",
    &[varargs("a", Ty::Any)],
    Ty::Any,
    split_gcd,
)
.borrow_objects();
pub static SQRT_MATCH: Op = Op::function(
    "slim_ca1_sqrt_match",
    "sympy_bela._runtime.slim_ca1_sqrt_match",
    &[pos("p", Ty::Any)],
    Ty::Any,
    sqrt_match,
);
pub static SQRT_NUMERIC: Op = Op::function(
    "slim_ca1_sqrt_numeric_denest",
    "sympy_bela._runtime.slim_ca1_sqrt_numeric_denest",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("r", Ty::Any),
        pos("d2", Ty::Any),
    ],
    Ty::Any,
    sqrt_numeric,
);
pub static ALGEBRAIC_ALIAS: Op = Op::function_alias(
    &ALGEBRAIC,
    "_algebraic_number_simplify",
    "sympy_bela._runtime._algebraic_number_simplify",
);
pub static SPLIT_GCD_ALIAS: Op =
    Op::function_alias(&SPLIT_GCD, "_split_gcd", "sympy_bela._runtime._split_gcd");
/// `simplify(expr)` for Bela's own Python code.
pub static PLAIN: Op = Op::function(
    "_plain_simplify",
    "sympy_bela._runtime._plain_simplify",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |ctx, a| super::simplify::heuristics::simplify_default(ctx, &a.value(0)),
);
crate::register_ops! { ALGEBRAIC, SUBSETS, SPLIT_GCD, SQRT_MATCH, SQRT_NUMERIC, ALGEBRAIC_ALIAS, SPLIT_GCD_ALIAS, PLAIN, }

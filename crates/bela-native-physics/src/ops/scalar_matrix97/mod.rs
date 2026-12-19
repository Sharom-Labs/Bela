//! Scalar circuit matrices with live source constructors and predicates.
use crate::object::{attr, base, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::quantum::QArg;
const HOME: &str = "sympy.physics.quantum.identitysearch";
fn item(c: &Ctx<'_>, matrix: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Ok(m) = c.host.matrix(matrix)
    {
        return m
            .data
            .first()
            .cloned()
            .map(Value::Expr)
            .ok_or_else(|| bela_core::Error::Index("list index out of range".into()).into());
    }
    slot::get_item(c, matrix, &Value::int(0))
}
fn is_scalar_nonsparse_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let represent =
        base::global_value(c, HOME, "represent", Value::Builtin("_scalar_represent97"))?;
    let mul = base::global_value(c, HOME, "Mul", Value::Builtin("_scalar_mul97"))?;
    let circuit = a.value(0);
    let circuit = if c.host.same_object(&circuit, &Value::None) {
        Value::None
    } else {
        circuit
    };
    let star_callable = if matches!(mul, Value::Builtin("_scalar_mul97")) {
        Value::Class("Mul".into())
    } else {
        mul.clone()
    };
    let items = match base::star_items(c, &star_callable, &circuit) {
        Err(crate::NativeError::Core(bela_core::Error::Type(message)))
            if matches!(mul, Value::Builtin("_scalar_mul97"))
                && message.starts_with("type() argument after * must be an iterable, not ") =>
        {
            return Err(bela_core::Error::Type(message.replacen(
                "type()",
                "sympy.core.mul.Mul()",
                1,
            ))
            .into());
        }
        result => result?,
    };
    let product = if matches!(mul, Value::Builtin("_scalar_mul97")) {
        Value::Expr(
            c.core.circuit_mul(
                items
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            ),
        )
    } else {
        base::construct(c, &mul, items, vec![])?
    };
    let matrix = if matches!(represent, Value::Builtin("_scalar_represent97")) {
        let expr = c.sympify_expr(&product)?;
        // A scalar representation does not inspect the qubit dimension.
        if expr.as_number().is_some() {
            Value::Expr(expr)
        } else {
            let n = c.index(&a.value(1), "nqubits")?;
            if !(0..63).contains(&n) {
                return Err(bela_core::Error::InvalidArgument(
                    "number of qubits is outside the native matrix dimension range".into(),
                )
                .into());
            }
            Value::Expr(
                c.core
                    .represent(&expr, &vec![("nqubits".into(), QArg::Int(n))])?,
            )
        }
    } else {
        base::construct(
            c,
            &represent,
            vec![product],
            vec![("nqubits".into(), a.value(1))],
        )?
    };
    let test = base::global_value(
        c,
        HOME,
        "isinstance",
        Value::Builtin("_scalar_isinstance97"),
    )?;
    let number = base::global_value(c, HOME, "Number", Value::Class("Number".into()))?;
    let numeric = if matches!(test, Value::Builtin("_scalar_isinstance97")) {
        c.sympify_expr(&matrix)
            .is_ok_and(|e| e.as_number().is_some())
    } else {
        c.truthy(&base::construct(
            c,
            &test,
            vec![matrix.clone(), number],
            vec![],
        )?)?
    };
    let only = a.value(2);
    if numeric {
        return if c.truthy(&only)? {
            c.host.rich_compare("==", &matrix, &Value::int(1))
        } else {
            Ok(Value::Bool(true))
        };
    }
    let trace = if !c.host.exports_containers()
        && let Ok(m) = c.host.matrix(&matrix)
    {
        Value::Expr(c.core.matrix_trace(&m)?)
    } else {
        attr::call(c, &matrix, "trace", vec![])?
    };
    let require_trace_identity = c.truthy(&only)?;
    let adjusted = if require_trace_identity {
        trace
    } else {
        c.host.div(c.core, &trace, &item(c, &matrix)?)?
    };
    let require_first_identity = c.truthy(&only)?;
    let identity = if require_first_identity {
        let equal = base::global_value(c, HOME, "equal_valued", Value::Builtin("_scalar_equal97"))?;
        let first = item(c, &matrix)?;
        if matches!(equal, Value::Builtin("_scalar_equal97")) {
            let op = &super::core_finish4::EQUAL;
            op.run(
                c,
                &crate::bind::bind(
                    op,
                    vec![first, Value::int(1)],
                    Vec::<(String, Value)>::new(),
                )?,
            )?
        } else {
            base::construct(c, &equal, vec![first, Value::int(1)], vec![])?
        }
    } else {
        Value::Bool(true)
    };
    let power = base::global_value(c, HOME, "pow", Value::Builtin("_scalar_pow97"))?;
    let dimension = if matches!(power, Value::Builtin("_scalar_pow97")) {
        Value::Expr(
            c.core
                .pow(&c.core.integer(2), &c.sympify_expr(&a.value(1))?)?,
        )
    } else {
        base::construct(c, &power, vec![Value::int(2), a.value(1)], vec![])?
    };
    let mut correct_trace = c.host.rich_compare("==", &adjusted, &dimension)?;
    // 0*I is scalar too: the trace quotient is 0/0, not a negative test.
    if !require_trace_identity
        && !require_first_identity
        && c.host
            .matrix(&matrix)
            .is_ok_and(|m| !m.data.is_empty() && m.data.iter().all(|e| e.is_zero()))
    {
        correct_trace = Value::Bool(true);
    }
    let boolean = base::global_value(c, HOME, "bool", Value::Builtin("_scalar_bool97"))?;
    let diagonal = if !c.host.exports_containers()
        && let Ok(m) = c.host.matrix(&matrix)
    {
        Value::Bool(c.core.matrix_is_diagonal(&m))
    } else {
        attr::call(c, &matrix, "is_diagonal", vec![])?
    };
    let result = if !c.truthy(&diagonal)? {
        diagonal
    } else if !c.truthy(&correct_trace)? {
        correct_trace
    } else {
        identity
    };
    if matches!(boolean, Value::Builtin("_scalar_bool97")) {
        Ok(Value::Bool(c.truthy(&result)?))
    } else {
        base::construct(c, &boolean, vec![result], vec![])
    }
}
pub static IS_SCALAR_NONSPARSE_MATRIX: Op = Op::function(
    "is_scalar_nonsparse_matrix",
    "sympy.physics.quantum.identitysearch.is_scalar_nonsparse_matrix",
    &[
        pos("circuit", Ty::Any),
        pos("nqubits", Ty::Any),
        pos("identity_only", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
    ],
    Ty::Any,
    is_scalar_nonsparse_matrix,
)
.borrow_objects();
crate::register_ops! { IS_SCALAR_NONSPARSE_MATRIX }

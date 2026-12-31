//! Linearizer block assembly using existing matrix math and live source hooks.
use crate::object::{attr, base, dict, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use std::sync::Arc;
use bela_core::Error;
use bela_core::matrix_data::Matrix;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::mechanics::linearize as lin;
const HOME: &str = "sympy.physics.mechanics.linearize";
/// Primitive C matrices are snapshots; all assembled matrices are local results.
fn matrix(m: Matrix) -> Value {
    matrix_owner::values::from_arc(Arc::new((m, crate::MatrixClass::MutableDense)))
}
fn global(c: &Ctx<'_>, name: &str, default: &'static str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Builtin(default))
}
fn empty(c: &Ctx<'_>) -> Result<Value> {
    let ctor = global(c, "Matrix", "_linearizer_matrix67")?;
    if matches!(ctor, Value::Builtin("_linearizer_matrix67")) {
        Ok(matrix(Matrix::new(0, 0, vec![])))
    } else {
        base::construct(c, &ctor, vec![], vec![])
    }
}
/// Capture Matrix before evaluating its list of source blocks.
fn stack(c: &Ctx<'_>, ctor: &Value, values: Vec<Value>) -> Result<Value> {
    if matches!(ctor, Value::Builtin("_linearizer_matrix67")) {
        let matrices = values
            .iter()
            .map(|v| c.host.matrix(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(matrix(lin::stack(&matrices.iter().collect::<Vec<_>>())?));
    }
    base::construct(c, ctor, vec![Value::List(values)], vec![])
}
fn zeros(c: &Ctx<'_>, rows: i64, cols: i64) -> Result<Value> {
    let function = global(c, "zeros", "_linearizer_zeros67")?;
    if matches!(function, Value::Builtin("_linearizer_zeros67")) {
        Ok(matrix(lin::zeros(c.core, rows, cols)?))
    } else {
        base::construct(
            c,
            &function,
            vec![Value::int(rows), Value::int(cols)],
            vec![],
        )
    }
}
/// Reuse the existing matrix add/multiply algorithms, not a new matrix model.
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let left = c.host.matrix(a)?;
        let right = c.host.matrix(b)?;
        return Ok(matrix(match op {
            Arith::Add => lin::add(c.core, &left, &right)?,
            Arith::Mul => lin::mul(c.core, &left, &right)?,
            _ => unreachable!("specific linearizer matrix operation"),
        }));
    }
    raw_ops::binary(c, op, a, b)
}
/// Keep source augmented-assignment slots for runtime coefficient overrides.
fn inplace_add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.inplace_operator("+", a, b)? {
        return Ok(value);
    }
    binary(c, Arith::Add, a, b)
}
fn mul(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    binary(c, Arith::Mul, a, b)
}
/// Source matrix joins through existing primitive math in standalone C.
fn join(c: &Ctx<'_>, value: &Value, name: &str, other: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let left = c.host.matrix(value)?;
        let right = c.host.matrix(&other)?;
        return Ok(matrix(if name == "row_join" {
            left.row_join(&right)?
        } else {
            left.col_join(&right)?
        }));
    }
    attr::call(c, value, name, vec![other])
}
fn transpose(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(matrix(c.host.matrix(value)?.transpose()));
    }
    attr::get(c, value, "T")
}
fn truth(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(!c.host.matrix(value)?.data.is_empty());
    }
    c.truthy(value)
}
fn sub(c: &Ctx<'_>, value: Value, point: &Value) -> Result<Value> {
    let function = global(c, "msubs", "msubs")?;
    if matches!(function, Value::Builtin("msubs")) && !c.host.exports_containers() {
        let pairs = if let Value::Dict(pairs) = point {
            pairs.clone()
        } else if let Some(state) = dict::of(point) {
            dict::items(c, &state)?
        } else {
            return Err(Error::Type("Expected an operating-point dictionary".into()).into());
        };
        let mut map = bela_core::hash::ExprMap::default();
        for (key, value) in pairs {
            map.insert(c.sympify_expr(&key)?, c.sympify_expr(&value)?);
        }
        let m = c.host.matrix(&value)?;
        let entries = bela_physics::mechanics::msubs_native_many(&m.data, &map)?;
        return Ok(matrix(Matrix::new(m.rows, m.cols, entries)));
    }
    base::construct(c, &function, vec![value, point.clone()], vec![])
}
fn operating_point(c: &Ctx<'_>, point: Value) -> Result<Value> {
    if c.host.instance_of(&point, &Value::Class("dict".into()))? {
        return Ok(point);
    }
    let class = global(c, "Iterable", "_linearizer_iterable67")?;
    let iterable = if matches!(class, Value::Builtin("_linearizer_iterable67")) {
        c.host.iterable(&point)?
    } else {
        c.host.instance_of(&point, &class)?
    };
    let out = if c.host.exports_containers() {
        c.host.dictionary(vec![])?
    } else {
        Value::Shared(dict::new(dict::Flavor::Dict).object())
    };
    if iterable {
        let iterator = iter::of(c, &point)?;
        while let Some(item) = c.host.next_item(&iterator)? {
            attr::call(c, &out, "update", vec![item])?;
        }
    }
    Ok(out)
}
fn simplify(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers() {
        bela_core::ext::simplify::for_engine(|| attr::call(c, &value, "simplify", vec![]))?;
        return Ok(value);
    }
    let m = c.host.matrix(&value)?;
    let entries = m
        .data
        .iter()
        .map(|e| c.core.simplify(e, Default::default()))
        .collect::<bela_core::Result<Vec<_>>>()?;
    Ok(matrix(Matrix::new(m.rows, m.cols, entries)))
}
fn linearize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !c.truthy(&attr::get(c, &this, "_setup_done")?)? {
        attr::call(c, &this, "_setup", vec![])?;
    }
    let point = operating_point(c, a.value(1))?;
    // A native constructor stores a namedtuple instance, not a snapshot
    // tuple. Resolve its iteration slot before falling back to the host.
    let dimension_iter = iter::of(c, &attr::get(c, &this, "_dims")?)?;
    let mut dimensions = Vec::new();
    while let Some(value) = c.host.next_item(&dimension_iter)? {
        dimensions.push(value);
    }
    if dimensions.len() != 6 {
        return Err(Error::InvalidArgument(if dimensions.len() > 6 {
            "too many values to unpack (expected 6)".into()
        } else {
            format!(
                "not enough values to unpack (expected 6, got {})",
                dimensions.len()
            )
        })
        .into());
    }
    let m = c.index(&dimensions[1], "dimension")?;
    let n = c.index(&dimensions[2], "dimension")?;
    let o = c.index(&dimensions[3], "dimension")?;
    let s = c.index(&dimensions[4], "dimension")?;
    let k = c.index(&dimensions[5], "dimension")?;
    let mut fields = vec![];
    for name in [
        "_M_qq", "_M_uqc", "_M_uqd", "_M_uuc", "_M_uud", "_M_uld", "_A_qq", "_A_uqc", "_A_uqd",
        "_A_qu", "_A_uuc", "_A_uud", "_B_u", "_C_0", "_C_1", "_C_2",
    ] {
        fields.push(attr::get(c, &this, name)?);
    }
    let [
        mqq,
        muqc,
        muqd,
        muuc,
        muud,
        muld,
        aqq,
        auqc,
        auqd,
        aqu,
        auuc,
        auud,
        bu,
        c0,
        c1,
        c2,
    ] = fields.as_slice()
    else {
        unreachable!()
    };
    let col2 = if o != 0 {
        let ctor = global(c, "Matrix", "_linearizer_matrix67")?;
        Some(stack(
            c,
            &ctor,
            vec![zeros(c, n, o)?, muuc.clone(), muud.clone()],
        )?)
    } else {
        None
    };
    let col3 = if k != 0 {
        let ctor = global(c, "Matrix", "_linearizer_matrix67")?;
        Some(stack(c, &ctor, vec![zeros(c, n + m, k)?, muld.clone()])?)
    } else {
        None
    };
    let unbound = |name: &str| {
        crate::NativeError::from(Error::UnboundLocal(format!(
            "cannot access local variable '{name}' where it is not associated with a value"
        )))
    };
    let mass = if n != 0 {
        let ctor = global(c, "Matrix", "_linearizer_matrix67")?;
        let col1 = stack(c, &ctor, vec![mqq.clone(), muqc.clone(), muqd.clone()])?;
        if o != 0 && k != 0 {
            let joined = join(
                c,
                &col1,
                "row_join",
                col2.clone().ok_or_else(|| unbound("col2"))?,
            )?;
            join(
                c,
                &joined,
                "row_join",
                col3.clone().ok_or_else(|| unbound("col3"))?,
            )?
        } else if o != 0 {
            join(
                c,
                &col1,
                "row_join",
                col2.clone().ok_or_else(|| unbound("col2"))?,
            )?
        } else {
            col1
        }
    } else if k != 0 {
        join(
            c,
            &col2.clone().ok_or_else(|| unbound("col2"))?,
            "row_join",
            col3.ok_or_else(|| unbound("col3"))?,
        )?
    } else {
        col2.ok_or_else(|| unbound("col2"))?
    };
    let mass = sub(c, mass, &point)?;
    let col1 = if n != 0 {
        let mut row1 = aqq.clone();
        if o != 0 {
            row1 = inplace_add(c, &row1, &mul(c, aqu, c1)?)?;
        }
        row1 = mul(c, &row1, c0)?;
        let row2 = if m != 0 {
            let mut row = auqc.clone();
            if o != 0 {
                row = inplace_add(c, &row, &mul(c, auuc, c1)?)?;
            }
            mul(c, &row, c0)?
        } else {
            empty(c)?
        };
        let row3 = if o - m + k != 0 {
            let mut row = auqd.clone();
            if o != 0 {
                row = inplace_add(c, &row, &mul(c, auud, c1)?)?;
            }
            mul(c, &row, c0)?
        } else {
            empty(c)?
        };
        let ctor = global(c, "Matrix", "_linearizer_matrix67")?;
        stack(c, &ctor, vec![row1, row2, row3])?
    } else {
        empty(c)?
    };
    let col2 = if o != 0 {
        let row1 = if n != 0 { mul(c, aqu, c2)? } else { empty(c)? };
        let row2 = if m != 0 { mul(c, auuc, c2)? } else { empty(c)? };
        let row3 = if o - m + k != 0 {
            mul(c, auud, c2)?
        } else {
            empty(c)?
        };
        let ctor = global(c, "Matrix", "_linearizer_matrix67")?;
        stack(c, &ctor, vec![row1, row2, row3])?
    } else {
        empty(c)?
    };
    let amat = if truth(c, &col1)? {
        if truth(c, &col2)? {
            join(c, &col1, "row_join", col2)?
        } else {
            col1
        }
    } else {
        col2
    };
    let amat = sub(c, amat, &point)?;
    let bmat = if s != 0 && o - m + k != 0 {
        let zero = zeros(c, n + m, s)?;
        let bmat = join(c, &zero, "col_join", bu.clone())?;
        sub(c, bmat, &point)?
    } else {
        empty(c)?
    };
    if c.truthy(&a.value(2))? {
        let perm = transpose(c, &attr::get(c, &this, "perm_mat")?)?;
        let solver = attr::get(c, &this, "linear_solver")?;
        let solved = base::construct(c, &solver, vec![mass.clone(), amat], vec![])?;
        let mut amat = mul(c, &perm, &solved)?;
        let mut bmat = if truth(c, &bmat)? {
            let perm = transpose(c, &attr::get(c, &this, "perm_mat")?)?;
            let solver = attr::get(c, &this, "linear_solver")?;
            let solved = base::construct(c, &solver, vec![mass, bmat], vec![])?;
            mul(c, &perm, &solved)?
        } else {
            bmat
        };
        if c.truthy(&a.value(3))? {
            amat = simplify(c, amat)?;
            bmat = simplify(c, bmat)?;
        }
        Ok(Value::Tuple(vec![amat, bmat]))
    } else {
        let (mut mass, mut amat, mut bmat) = (mass, amat, bmat);
        if c.truthy(&a.value(3))? {
            mass = simplify(c, mass)?;
            amat = simplify(c, amat)?;
            bmat = simplify(c, bmat)?;
        }
        Ok(Value::Tuple(vec![mass, amat, bmat]))
    }
}
pub static LINEARIZE: Op = Op::method(
    "Linearizer.linearize",
    "sympy.physics.mechanics.linearize.Linearizer.linearize",
    "Linearizer",
    &[
        pos("self", Ty::Any),
        opt("op_point", Ty::Any, Lit::None),
        opt("A_and_B", Ty::Any, Lit::Bool(false)),
        opt("simplify", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    linearize,
)
.borrow_objects();
crate::register_ops! {LINEARIZE}

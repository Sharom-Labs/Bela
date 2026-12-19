//! Explicit tensor algorithms: representation policy over existing kernels.
use crate::op::{Lit, opt, pos, varargs};
use crate::context::readers::list;
use crate::ops::arrays::array_of;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_native_matrix_support as matrix_owner;
use bela_tensor::array as ar;
use bela_tensor::array::Array;
use bela_tensor::array::Storage;
use bela_tensor::array::snapshot::Class;
use bela_tensor::array_expr as ae;
struct Capture {
    array: Array,
    class: Class,
    source: Option<Value>,
    is_array: bool,
}
fn tree(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let items = match v {
        Value::List(v) | Value::Tuple(v) => Some(v.clone()),
        Value::Foreign(_) if matches!(c.host.type_name(v).as_str(), "list" | "tuple" | "Tuple") => {
            Some(list(c, v)?)
        }
        _ => None,
    };
    if let Some(items) = items {
        let values = items
            .iter()
            .map(|v| tree(c, v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(c.core.tuple(&values)?);
    }
    c.sympify_expr(v)
}
fn capture(c: &Ctx<'_>, v: &Value) -> Result<Capture> {
    if bela_native_tensor_support::ARRAY.get(v).is_some()
        || bela_native_tensor_support::owner::snapshot(c, v)?.is_some()
    {
        let x = array_of(c, v)?;
        return Ok(Capture {
            array: x.materialize(c)?,
            class: x.snapshot.class,
            source: x.source.clone(),
            is_array: true,
        });
    }
    let e = tree(c, v)?;
    let array = ar::expr::scan(&e)?;
    let is_array = !array.shape.is_empty();
    Ok(Capture {
        array,
        class: Class::ImmutableDense,
        source: None,
        is_array,
    })
}
fn symbolic(c: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    if let Value::Expr(e) = v {
        if ae::is_array_expr(e)
            || ae::is_codegen(e)
            || bela_matrices::expressions::is(e, bela_matrices::MatClass::MatrixSymbol)
        {
            return Ok(Some(e.clone()));
        }
    }
    let _ = c;
    Ok(None)
}
fn output(c: &Ctx<'_>, array: Array, class: Class, source: Option<Value>) -> Result<Value> {
    super::arrays::methods::output(c, array, class, source)
}
fn axes(c: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    list(c, v)?
        .iter()
        .map(|v| {
            usize::try_from(c.index(v, "axis")?)
                .map_err(|_| Error::InvalidArgument("negative axis".into()).into())
        })
        .collect()
}
fn contract(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let diagonal = a.op.name == "tensordiagonal";
    let groups = a
        .varargs
        .iter()
        .map(|v| axes(c, v))
        .collect::<Result<Vec<_>>>()?;
    if let Some(e) = symbolic(c, &a.value(0))? {
        return Ok(Value::Expr(if diagonal {
            ae::diagonal::diagonal(c.core, &e, groups, false)?
        } else {
            ae::contraction::contraction(c.core, &e, groups)?
        }));
    }
    let x = capture(c, &a.value(0))?;
    let array = ar::ops::contract(c.core, &x.array, &groups, diagonal)?;
    if array.shape.is_empty() {
        return Ok(Value::Expr(ar::expr::dense(c.core, &array)?[0].clone()));
    }
    output(c, array, x.class, x.source)
}
macro_rules! contractions{($($id:ident,$name:literal,$axes:literal;)*)=>{$(
 pub static $id:Op=Op::function($name,concat!("sympy.tensor.array.arrayop.",$name),&[pos("array",Ty::Any),varargs($axes,Ty::Any)],Ty::Any,contract);
 )*};}
contractions! {CONTRACT,"tensorcontraction","contraction_axes";DIAGONAL,"tensordiagonal","diagonal_axes";}
pub static DERIVE: Op = Op::function(
    "derive_by_array",
    "sympy.tensor.array.arrayop.derive_by_array",
    &[pos("expr", Ty::Any), pos("dx", Ty::Any)],
    Ty::Any,
    |c, a| {
        let x = capture(c, &a.value(0))?;
        let y = capture(c, &a.value(1))?;
        if y.is_array {
            for (_, v) in ar::expr::entries(&y.array) {
                if matches!(v.node(), bela_core::Node::Opaque(_, _)) {
                    // Actual runtime expressions own this protocol. In
                    // particular, do not turn a property's exception into a
                    // false cached opaque-class flag.
                    let variable = c.host.get_attr(&Value::Expr(v), "_diff_wrt")?;
                    if !c.host.truthy(&variable)? {
                        return Err(
                            Error::InvalidArgument("cannot derive by this array".into()).into()
                        );
                    }
                }
            }
        }
        let array = ar::ops::derive(c.core, &x.array, &y.array, y.is_array)?;
        if !x.is_array && !y.is_array {
            return Ok(Value::Expr(ar::expr::dense(c.core, &array)?[0].clone()));
        }
        let class = if matches!(&array.storage, Storage::Sparse(_)) {
            Class::ImmutableSparse
        } else {
            Class::ImmutableDense
        };
        output(c, array, class, None)
    },
);
pub static PERMUTE: Op = Op::function(
    "permutedims",
    "sympy.tensor.array.arrayop.permutedims",
    &[
        pos("expr", Ty::Any),
        opt("perm", Ty::Any, Lit::None),
        opt("index_order_old", Ty::Any, Lit::None),
        opt("index_order_new", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let perm = a.value(1);
        let old = a.value(2);
        let new = a.value(3);
        if !perm.is_none() {
            if !new.is_none() {
                return Err(Error::InvalidArgument(
                    "index_order_new cannot be defined with permutation".into(),
                )
                .into());
            }
            if !old.is_none() {
                return Err(Error::InvalidArgument(
                    "index_order_old cannot be defined with permutation".into(),
                )
                .into());
            }
        } else if old.is_none() || new.is_none() {
            return Err(Error::InvalidArgument("Permutation not defined".into()).into());
        }
        let sym = symbolic(c, &a.value(0))?;
        let x = if sym.is_none() {
            Some(capture(c, &a.value(0))?)
        } else {
            None
        };
        let rank = if let Some(e) = &sym {
            ae::get_rank(e)? as usize
        } else {
            x.as_ref().unwrap().array.shape.len()
        };
        let native_permutation = if !c.host.exports_containers() {
            (crate::kernel::combinatorics().try_af)(c, &perm)?
        } else {
            None
        };
        let p = if let Some(array) = native_permutation {
            array
        } else if !perm.is_none() {
            let value = if (crate::kernel::combinatorics().is_object)(&perm)
                || c.host.has_attr(&perm, "array_form")
            {
                c.host.get_attr(&perm, "array_form")?
            } else {
                perm
            };
            axes(c, &value)?
        } else if !old.is_none() {
            let from = list(c, &old)?;
            let to = list(c, &new)?;
            // SymPy resolves index labels before normalizing raw sequences.
            let rank = if matches!(a.value(0), Value::List(_) | Value::Tuple(_))
                || matches!(
                    c.host.type_name(&a.value(0)).as_str(),
                    "list" | "tuple" | "Tuple"
                ) {
                0
            } else {
                rank
            };
            let unique = |vs: &[Value]| -> Result<usize> {
                let mut out: Vec<&Value> = vec![];
                for v in vs {
                    let mut found = false;
                    for w in &out {
                        if c.host.eq(v, w)? {
                            found = true;
                            break;
                        }
                    }
                    if !found {
                        out.push(v);
                    }
                }
                Ok(out.len())
            };
            if unique(&to)? != rank {
                return Err(Error::InvalidArgument(
                    "wrong number of indices in index_order_new".into(),
                )
                .into());
            }
            if unique(&from)? != rank {
                return Err(Error::InvalidArgument(
                    "wrong number of indices in index_order_old".into(),
                )
                .into());
            }
            let mut p = vec![];
            for v in to {
                let mut found = None;
                for (i, w) in from.iter().enumerate() {
                    if c.host.eq(w, &v)? {
                        found = Some(i);
                        break;
                    }
                }
                p.push(found.ok_or_else(|| {
                    Error::InvalidArgument(
                        "index_order_new and index_order_old must have the same indices".into(),
                    )
                })?);
            }
            p
        } else {
            (0..rank).rev().collect()
        };
        if let Some(e) = sym {
            return Ok(Value::Expr(ae::permute::permute_dims(c.core, &e, &p)?));
        }
        let x = x.unwrap();
        let array = ar::ops::permute(c.core, &x.array, &p)?;
        output(c, array, x.class, x.source)
    },
);

/// `_arrayfy`: preserve a scalar (and a sole existing array) verbatim;
/// turn matrices and list/tuple trees into immutable dense arrays.
fn arrayfy(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if bela_native_tensor_support::ARRAY.get(&value).is_some()
        || bela_native_tensor_support::owner::snapshot(c, &value)?.is_some()
    {
        return Ok(value);
    }
    let sequence = matches!(value, Value::List(_) | Value::Tuple(_))
        || matches!(
            c.host.type_name(&value).as_str(),
            "list" | "tuple" | "Tuple"
        );
    let matrix = matrix_owner::get(&value).is_some()
        || c.host
            .instance_of(&value, &Value::Class("MatrixBase".into()))?;
    if sequence || matrix {
        let x = capture(c, &value)?;
        return output(c, x.array, Class::ImmutableDense, None);
    }
    Ok(value)
}

pub static PRODUCT: Op = Op::function(
    "tensorproduct",
    "sympy.tensor.array.arrayop.tensorproduct",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        if a.varargs.is_empty() {
            return Ok(Value::Expr(c.core.one()));
        }
        if a.varargs.len() == 1 {
            return arrayfy(c, a.varargs[0].clone());
        }
        let expressions = a
            .varargs
            .iter()
            .map(|v| c.host.basic_expr(v))
            .collect::<Result<Vec<_>>>()?;
        if expressions.iter().flatten().any(|e| {
            ae::is_array_expr(e)
                || ae::is_codegen(e)
                || bela_matrices::expressions::is(e, bela_matrices::MatClass::MatrixSymbol)
        }) {
            let args = a
                .varargs
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(ae::product::new(c.core, args, false)?));
        }
        let mut result = arrayfy(c, a.varargs[0].clone())?;
        for next in &a.varargs[1..] {
            let right = arrayfy(c, next.clone())?;
            let left_array = bela_native_tensor_support::ARRAY.get(&result).is_some()
                || bela_native_tensor_support::owner::snapshot(c, &result)?.is_some();
            let right_array = bela_native_tensor_support::ARRAY.get(&right).is_some()
                || bela_native_tensor_support::owner::snapshot(c, &right)?.is_some();
            result = if left_array && right_array {
                let left = capture(c, &result)?;
                let right = capture(c, &right)?;
                let sparse = matches!(left.array.storage, Storage::Sparse(_))
                    && matches!(right.array.storage, Storage::Sparse(_));
                let array = ar::ops::product(c.core, &[left.array, right.array], sparse)?;
                output(
                    c,
                    array,
                    if sparse {
                        Class::ImmutableSparse
                    } else {
                        Class::ImmutableDense
                    },
                    None,
                )?
            } else if left_array || right_array {
                let (array, scalar) = if left_array {
                    (&result, &right)
                } else {
                    (&right, &result)
                };
                let x = capture(c, array)?;
                let scalar = capture(c, scalar)?;
                let sparse = matches!(x.array.storage, Storage::Sparse(_));
                let product = if left_array {
                    ar::ops::product(c.core, &[x.array, scalar.array], sparse)?
                } else {
                    ar::ops::product(c.core, &[scalar.array, x.array], sparse)?
                };
                output(c, product, x.class, x.source)?
            } else {
                crate::raw_ops::binary(c, crate::Arith::Mul, &result, &right)?
            };
        }
        Ok(result)
    },
)
.borrow_objects();
crate::register_ops! { PRODUCT, }

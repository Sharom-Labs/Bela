//! The stateful array-to-indexed visitor over ordinary general-object fields.
//! Descriptors scaffolded with `just new-op --class`.
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, generator, iter, slot};
use crate::{Args, Arith, Ctx, Op, Result, Ty, Value, op::pos};
use bela_core::Error;
use bela_tensor::array_expr as ae;
pub const MODULE: &str = "sympy.tensor.array.expressions.from_array_to_indexed";

pub static CONVERTARRAYTOINDEXED_DUNDER_INIT: Op = Op::method(
    "_ConvertArrayToIndexed.__init__",
    "sympy.tensor.array.expressions.from_array_to_indexed._ConvertArrayToIndexed.__init__",
    "_ConvertArrayToIndexed",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        attr::set(c, &a.value(0), "count_dummies", Value::int(0))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static CONVERTARRAYTOINDEXED_DO_CONVERT: Op = Op::method(
    "_ConvertArrayToIndexed.do_convert",
    "sympy.tensor.array.expressions.from_array_to_indexed._ConvertArrayToIndexed.do_convert",
    "_ConvertArrayToIndexed",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("indices", Ty::Any),
    ],
    Ty::Any,
    |c, a| convert(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub fn owned(c: &Ctx<'_>, value: Value) -> Result<Value> {
    crate::object::copy::adopt_snapshot(c, c.host.adopt(&value)?)
}
pub fn list(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    owned(c, Value::List(values))
}
pub fn item(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    slot::get_item(c, value, &Value::int_u64(index as u64))
}
pub fn slice(c: &Ctx<'_>, value: &Value, start: Value, stop: Value) -> Result<Value> {
    slot::get_item(
        c,
        value,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start,
            stop,
            step: Value::None,
            original: None,
        })),
    )
}
pub fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, a, b)
}
pub fn recurse(c: &Ctx<'_>, owner: &Value, expr: Value, indices: Value) -> Result<Value> {
    attr::call(c, owner, "do_convert", vec![expr, indices])
}
pub fn is(c: &Ctx<'_>, expr: &Value, class: &str) -> Result<bool> {
    let class = base::global_value(c, MODULE, class, Value::Class(class.into()))?;
    c.host.instance_of(expr, &class)
}
pub fn rank(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    base::call_helper(c, MODULE, "get_rank", vec![expr], |c, args| {
        super::array_editor9::rank_impl(c, &args[0])
    })
}
pub fn shape(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    base::call_helper(c, MODULE, "get_shape", vec![expr], |c, args| {
        shape_impl(c, &args[0])
    })
}
pub fn fromiter(c: &Ctx<'_>, name: &str) -> Result<Option<Value>> {
    if !c.host.exports_containers() {
        return Ok(None);
    }
    let class = base::global_value(c, MODULE, name, Value::Class(name.into()))?;
    attr::get(c, &class, "fromiter").map(Some)
}
pub fn aggregate(c: &Ctx<'_>, name: &str, function: Option<Value>, values: Value) -> Result<Value> {
    if let Some(function) = function {
        return c.host.call_object(&function, vec![values]);
    }
    let values = iter::items(c, &values)?
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(if name == "Mul" {
        c.core.mul(values)?
    } else {
        c.core.add(values)?
    }))
}
pub fn accumulated(
    c: &Ctx<'_>,
    initial: i64,
    multiply: bool,
    values: impl FnOnce() -> Result<Vec<Value>>,
) -> Result<Vec<Value>> {
    let function = if c.host.exports_containers() {
        Some(base::global_value(c, MODULE, "accumulate", Value::None)?)
    } else {
        None
    };
    let mut input = vec![Value::int(initial)];
    input.extend(values()?);
    if let Some(function) = function {
        let mut args = vec![list(c, input)?];
        if multiply {
            let operator = base::global_value(c, MODULE, "operator", Value::None)?;
            args.push(attr::get(c, &operator, "mul")?);
        }
        let result = c.host.call_object(&function, args)?;
        return iter::items(c, &result);
    }
    let mut out = vec![input[0].clone()];
    for value in &input[1..] {
        out.push(binary(
            c,
            if multiply { Arith::Mul } else { Arith::Add },
            out.last().unwrap(),
            value,
        )?);
    }
    Ok(out)
}
pub fn arguments(c: &Ctx<'_>, expr: &Value) -> Result<Value> {
    attr::get(c, expr, "args")
}
pub fn convert(c: &Ctx<'_>, owner: &Value, expr: &Value, indices: &Value) -> Result<Value> {
    if is(c, expr, "ArrayTensorProduct")? {
        let cumulative = accumulated(c, 0, false, || {
            let args = arguments(c, expr)?;
            let it = iter::of(c, &args)?;
            let mut ranks = Vec::new();
            while let Some(arg) = c.host.next_object(&it)? {
                ranks.push(rank(c, arg)?);
            }
            Ok(ranks)
        })?;
        let n = slot::len(c, &arguments(c, expr)?)?;
        let mut groups = Vec::new();
        for i in 0..n {
            groups.push(slice(
                c,
                indices,
                cumulative
                    .get(i)
                    .cloned()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?,
                cumulative
                    .get(i + 1)
                    .cloned()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?,
            )?);
        }
        let function = fromiter(c, "Mul")?;
        let args = arguments(c, expr)?;
        let args = iter::of(c, &args)?;
        let groups = iter::of(c, &Value::List(groups))?;
        let values = generator::generator(vec![owner.clone(), args, groups], |c, locals| {
            let Some(arg) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            let Some(indices) = c.host.next_object(&locals[2])? else {
                return Ok(None);
            };
            recurse(c, &locals[0], arg, indices).map(Some)
        });
        return aggregate(c, "Mul", function, values);
    }
    if is(c, expr, "ArrayContraction")? {
        let inner = attr::get(c, expr, "expr")?;
        let n = c
            .host
            .index_integer(&rank(c, inner)?)?
            .to_i64()
            .ok_or(Error::Memory)?
            .max(0) as usize;
        let new = list(c, vec![Value::None; n])?;
        let limits = list(c, vec![])?;
        let bottom = shape(c, attr::get(c, expr, "expr")?)?;
        let contractions = attr::get(c, expr, "contraction_indices")?;
        let it = iter::of(c, &contractions)?;
        while let Some(group) = c.host.next_object(&it)? {
            let count = attr::get(c, owner, "count_dummies")?;
            let name = format!("d{}", c.host.format_object(&count)?);
            let dummy = base::call_global(
                c,
                MODULE,
                "Dummy",
                vec![Value::str(&name)],
                vec![],
                |c, _| Ok(Value::Expr(c.core.dummy(Some(&name), &[], None)?)),
            )?;
            let count = attr::get(c, owner, "count_dummies")?;
            let next = match c.host.inplace_operator("+", &count, &Value::int(1))? {
                Some(v) => v,
                None => binary(c, Arith::Add, &count, &Value::int(1))?,
            };
            attr::set(c, owner, "count_dummies", next)?;
            let dim = slot::get_item(c, &bottom, &item(c, &group, 0)?)?;
            let end = binary(c, Arith::Sub, &dim, &Value::int(1))?;
            attr::call(
                c,
                &limits,
                "append",
                vec![Value::Tuple(vec![dummy.clone(), Value::int(0), end])],
            )?;
            let positions = iter::of(c, &group)?;
            while let Some(index) = c.host.next_object(&positions)? {
                slot::set_item(c, &new, index, dummy.clone())?;
            }
        }
        let mut j = 0;
        for i in 0..slot::len(c, &new)? {
            if matches!(item(c, &new, i)?, Value::None) {
                slot::set_item(c, &new, Value::int_u64(i as u64), item(c, indices, j)?)?;
                j += 1;
            }
        }
        let body = recurse(c, owner, attr::get(c, expr, "expr")?, new)?;
        let mut args = vec![body];
        args.extend(iter::items(c, &limits)?);
        return base::call_global(c, MODULE, "Sum", args, vec![], |c, args| {
            let body = c.sympify_expr(&args[0])?;
            let limits = args[1..]
                .iter()
                .map(|v| {
                    let parts = iter::items(c, v)?
                        .iter()
                        .map(|v| c.sympify_expr(v))
                        .collect::<Result<Vec<_>>>()?;
                    Ok(c.core.tuple(&parts)?)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(c.core.limits_new(
                bela_core::Compound::Sum,
                &body,
                &limits,
                1,
            )?))
        });
    }
    if is(c, expr, "ArrayDiagonal")? {
        let n = c
            .host
            .index_integer(&rank(c, attr::get(c, expr, "expr")?)?)?
            .to_i64()
            .ok_or(Error::Memory)?
            .max(0) as usize;
        let new = list(c, vec![Value::None; n])?;
        let groups = attr::get(c, expr, "diagonal_indices")?;
        let range = list(
            c,
            (0..slot::len(c, indices)?)
                .map(|i| Value::int_u64(i as u64))
                .collect(),
        )?;
        // Retain the independently certified rectangular-diagonal correction:
        // positions belong to the inner tensor, not the reduced output rank.
        let r = rank(c, attr::get(c, expr, "expr")?)?;
        let positions = if !c.host.exports_containers() && matches!(expr, Value::Expr(_)) {
            // Default immutable mathematical node: reuse its index-bookkeeping
            // kernel. Hosted expressions retain the live classmethod lookup.
            let raw = c.convert(expr)?;
            let groups = ae::groups(&raw)?;
            let n = c
                .host
                .index_integer(&r)?
                .to_i64()
                .ok_or(Error::Memory)?
                .max(0) as usize;
            let indices = (0..slot::len(c, indices)?).collect::<Vec<_>>();
            Value::List(
                ae::utils::diagonal_push_down(&groups, &indices, n)
                    .into_iter()
                    .map(|p| match p {
                        Some(ae::utils::Pos::Axis(i)) => Value::int_u64(i as u64),
                        Some(ae::utils::Pos::Group(g)) => {
                            Value::Tuple(g.into_iter().map(|i| Value::int_u64(i as u64)).collect())
                        }
                        None => Value::None,
                    })
                    .collect(),
            )
        } else {
            attr::call(c, expr, "_push_indices_down", vec![groups, range, r])?
        };
        let left = iter::of(c, &positions)?;
        let right = iter::of(c, indices)?;
        while let Some(position) = c.host.next_object(&left)? {
            let Some(index) = c.host.next_object(&right)? else {
                break;
            };
            let iterable = matches!(position, Value::Tuple(_) | Value::List(_))
                || c.host.instance_of(
                    &position,
                    &base::global_value(
                        c,
                        "collections.abc",
                        "Iterable",
                        Value::Class("Iterable".into()),
                    )?,
                )?;
            if iterable {
                for j in iter::items(c, &position)? {
                    slot::set_item(c, &new, j, index.clone())?;
                }
            } else {
                slot::set_item(c, &new, position, index)?;
            }
        }
        return recurse(c, owner, attr::get(c, expr, "expr")?, new);
    }
    if is(c, expr, "PermuteDims")? {
        let permutation = attr::get(c, expr, "permutation")?;
        let permuted = base::call_helper(
            c,
            MODULE,
            "_apply_permutation_to_list",
            vec![permutation, indices.clone()],
            |c, args| permutation_impl(c, &args[0], &args[1]),
        )?;
        return recurse(c, owner, attr::get(c, expr, "expr")?, permuted);
    }
    if is(c, expr, "ArrayAdd")? {
        let function = fromiter(c, "Add")?;
        let args = iter::of(c, &arguments(c, expr)?)?;
        let values =
            generator::generator(vec![owner.clone(), args, indices.clone()], |c, locals| {
                let Some(arg) = c.host.next_object(&locals[1])? else {
                    return Ok(None);
                };
                recurse(c, &locals[0], arg, locals[2].clone()).map(Some)
            });
        return aggregate(c, "Add", function, values);
    }
    if is(c, expr, "_ArrayExpr")? {
        let indices = Value::Tuple(iter::items(c, indices)?);
        if !c.host.exports_containers()
            && let Value::Expr(e) = expr
        {
            let indices = iter::items(c, &indices)?
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(ae::elements::getitem(e, indices)?));
        }
        return attr::call(c, expr, "__getitem__", vec![indices]);
    }
    if is(c, expr, "ArrayElementwiseApplyFunc")? {
        let f = attr::get(c, expr, "function")?;
        let arg = recurse(c, owner, attr::get(c, expr, "expr")?, indices.clone())?;
        return c.host.call_kw_preserving(&f, vec![arg], vec![]);
    }
    if is(c, expr, "Reshape")? {
        let up = attr::get(c, expr, "shape")?;
        let down = shape(c, attr::get(c, expr, "expr")?)?;
        let cumulative = accumulated(c, 1, true, || iter::items(c, &iter::reversed(c, &up)?))?;
        let function = fromiter(c, "Add")?;
        let reversed = iter::reversed(c, indices)?;
        let strides = iter::of(c, &Value::List(cumulative))?;
        let values = generator::generator(vec![reversed, strides], |c, locals| {
            let Some(index) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let Some(stride) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            binary(c, Arith::Mul, &index, &stride).map(Some)
        });
        let one = aggregate(c, "Add", function, values)?;
        let mut dest = vec![Value::None; iter::items(c, &down)?.len()];
        let dimensions = iter::reversed(c, &down)?;
        let mut stride = Value::int(1);
        let mut i = 0;
        while let Some(dimension) = c.host.next_object(&dimensions)? {
            let first = c.truthy(&c.host.rich_compare("==", &stride, &Value::int(1))?)?;
            let mut index = if first {
                one.clone()
            } else {
                crate::raw_ops::floor_divide(c, &one, &stride)?
            };
            if i != slot::len(c, &down)?.wrapping_sub(1) {
                index = crate::raw_ops::remainder(c, &index, &dimension)?;
            }
            // The source's destination is an ordinary list; callbacks may
            // alter shape_down after allocation, so keep its IndexError.
            let place = dest
                .get_mut(i)
                .ok_or_else(|| Error::Index("list assignment index out of range".into()))?;
            *place = index;
            stride = match c.host.inplace_operator("*", &stride, &dimension)? {
                Some(v) => v,
                None => binary(c, Arith::Mul, &stride, &dimension)?,
            };
            i += 1;
        }
        dest.reverse();
        return recurse(c, owner, attr::get(c, expr, "expr")?, list(c, dest)?);
    }
    if let Some(value) = scalar_wrapper(c, owner, expr, indices)? {
        return Ok(value);
    }
    base::call_helper(
        c,
        MODULE,
        "_get_array_element_or_slice",
        vec![expr.clone(), indices.clone()],
        |c, args| element_impl(c, args[0].clone(), args[1].clone()),
    )
}

/// Already-adopted scalar-wrapper traversal (matrix-array follow-up note).
/// Mathematical classification reuses the engine; recursive calls still go
/// through the visitor's live method and ordinary counter fields.
pub fn scalar_wrapper(
    c: &Ctx<'_>,
    owner: &Value,
    expr: &Value,
    indices: &Value,
) -> Result<Option<Value>> {
    let Some(node) = c.host.basic_expr(expr)? else {
        return Ok(None);
    };
    let contains = ae::utils::contains_array_operation;
    let kind = match node.node() {
        bela_core::Node::Add(_) => "Add",
        bela_core::Node::Mul(_)
            if contains(&node)
                && node
                    .args()
                    .iter()
                    .all(|a| ae::shape::get_rank(a).is_ok_and(|r| r == 0)) =>
        {
            "Mul"
        }
        bela_core::Node::Pow(_)
            if contains(&node)
                && node
                    .args()
                    .iter()
                    .all(|a| ae::shape::get_rank(a).is_ok_and(|r| r == 0)) =>
        {
            "Pow"
        }
        _ => return Ok(None),
    };
    let mut values = Vec::new();
    for value in iter::items(c, &arguments(c, expr)?)? {
        let part = c.sympify_expr(&value)?;
        let keep = !contains(&part) && ae::to_indexed::plain_scalar_operand(&part)?;
        values.push(if keep {
            value
        } else {
            recurse(c, owner, value, indices.clone())?
        });
    }
    base::call_global(c, MODULE, kind, values, vec![], |c, args| {
        let values = args
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(match kind {
            "Add" => c.core.add(values)?,
            "Mul" => c.core.mul(values)?,
            _ => c.core.pow(&values[0], &values[1])?,
        }))
    })
    .map(Some)
}

pub fn public_convert(c: &Ctx<'_>, expr: Value, indices: Value) -> Result<Value> {
    let visitor = base::call_global(
        c,
        MODULE,
        "_ConvertArrayToIndexed",
        vec![],
        vec![],
        |c, _| base::construct(c, &Value::ClassIdentity(CLASS.identity()), vec![], vec![]),
    )?;
    attr::call(c, &visitor, "do_convert", vec![expr, indices])
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.tensor.array.expressions.from_array_to_indexed._ConvertArrayToIndexed",
    name: "_ConvertArrayToIndexed",
    module: MODULE,
    properties: &[],
    methods: &[
        &CONVERTARRAYTOINDEXED_DUNDER_INIT,
        &CONVERTARRAYTOINDEXED_DO_CONVERT,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::Dict,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_ops! {
    CONVERTARRAYTOINDEXED_DUNDER_INIT,
    CONVERTARRAYTOINDEXED_DO_CONVERT,
    APPLY_PERMUTATION_TO_LIST,
    GET_SHAPE,
    GET_ARRAY_ELEMENT_OR_SLICE,
}

/// `_apply_permutation_to_list(perm: sympy.combinatorics.permutations.Permutation, target_list: list)`
pub static APPLY_PERMUTATION_TO_LIST: Op = Op::function(
    "_apply_permutation_to_list",
    "sympy.tensor.array.expressions.utils._apply_permutation_to_list",
    &[pos("perm", Ty::Any), pos("target_list", Ty::Any)],
    Ty::Any,
    apply_permutation_to_list,
)
.annotations(&[
    ("perm", "sympy.combinatorics.permutations.Permutation"),
    ("target_list", "list"),
])
.builtin_annotations()
.borrow_objects();

pub fn permutation_impl(c: &Ctx<'_>, perm: &Value, target: &Value) -> Result<Value> {
    // An unhosted expression is the engine's immutable Permutation node;
    // caller-defined objects go through their own size and call protocols.
    if !c.host.exports_containers() && matches!(perm, Value::Expr(e) if ae::perm::af_of(e).is_ok())
    {
        let af = ae::perm::af_of(&c.convert(perm)?)?;
        let out = list(c, vec![Value::None; af.len()])?;
        let items = iter::of(c, target)?;
        let mut i = 0;
        while let Some(value) = c.host.next_object(&items)? {
            let at = af
                .get(i)
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            slot::set_item(c, &out, Value::int_u64(*at as u64), value)?;
            i += 1;
        }
        return Ok(out);
    }
    let size = c
        .host
        .index_integer(&attr::get(c, perm, "size")?)?
        .to_i64()
        .ok_or(Error::Memory)?
        .max(0) as usize;
    let out = list(c, vec![Value::None; size])?;
    let items = iter::of(c, target)?;
    let mut i = 0;
    while let Some(value) = c.host.next_object(&items)? {
        let index = c.host.call_object(perm, vec![Value::int_u64(i)])?;
        slot::set_item(c, &out, index, value)?;
        i += 1;
    }
    Ok(out)
}
pub fn apply_permutation_to_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    permutation_impl(c, &a.value(0), &a.value(1))
}

/// `get_shape(expr)`
pub static GET_SHAPE: Op = Op::function(
    "get_shape",
    "sympy.tensor.array.expressions.array_expressions.get_shape",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    get_shape,
)
.borrow_objects();

pub fn shape_impl(c: &Ctx<'_>, expr: &Value) -> Result<Value> {
    if c.host.optional_attribute(expr, "shape")?.is_some() {
        attr::get(c, expr, "shape")
    } else {
        Ok(Value::Tuple(vec![]))
    }
}
pub fn get_shape(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    shape_impl(c, &a.value(0))
}

/// `_get_array_element_or_slice(expr, indices)`
pub static GET_ARRAY_ELEMENT_OR_SLICE: Op = Op::function(
    "_get_array_element_or_slice",
    "sympy.tensor.array.expressions.array_expressions._get_array_element_or_slice",
    &[pos("expr", Ty::Any), pos("indices", Ty::Any)],
    Ty::Any,
    get_array_element_or_slice,
)
.borrow_objects();

pub fn element_impl(c: &Ctx<'_>, expr: Value, indices: Value) -> Result<Value> {
    base::call_global(
        c,
        "sympy.tensor.array.expressions.array_expressions",
        "ArrayElement",
        vec![expr, indices],
        vec![],
        |c, args| {
            let indices = iter::items(c, &args[1])?
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(ae::elements::array_element(
                c.core,
                &c.sympify_expr(&args[0])?,
                indices,
            )?))
        },
    )
}
pub fn get_array_element_or_slice(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    element_impl(c, a.value(0), a.value(1))
}

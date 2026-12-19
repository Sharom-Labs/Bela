//! Live Weyl matrix composition and corrected G2 word reduction.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::{Error, Integer};

const MODULE: &str = "sympy.liealgebras.weyl_group";

/// `element_order(self, weylelt)`.
pub static WEYLGROUP_ELEMENT_ORDER: Op = Op::method(
    "WeylGroup.element_order",
    "sympy.liealgebras.weyl_group.WeylGroup.element_order",
    "WeylGroup",
    &[pos("self", Ty::Any), pos("weylelt", Ty::Any)],
    Ty::Any,
    element_order,
)
.borrow_objects();

/// Each source series expression reads the receiver's current Cartan child.
fn series(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &attr::get(c, receiver, "cartan_type")?, "series")
}

/// Resolve the live eye binding, using the shared operation for its default.
fn identity(c: &Ctx<'_>, size: Value) -> Result<Value> {
    let function = c.host.module_value(MODULE, "eye", Value::Builtin("eye"))?;
    if matches!(function, Value::Builtin("eye")) {
        return c
            .host
            .call_operation(c, crate::find("eye").expect("shared eye"), vec![size]);
    }
    if let Some(operation) = c.host.native_function(&function) {
        return c.host.call_operation(c, operation, vec![size]);
    }
    c.host.call_kw_preserving(&function, vec![size], vec![])
}

/// Keep repeated method calls and in-place multiplication as live protocols.
fn matrix_order(
    c: &Ctx<'_>,
    receiver: &Value,
    word: &Value,
    size: Value,
    increment_size: bool,
) -> Result<Value> {
    let mut matrix = attr::call(c, receiver, "matrix_form", vec![word.clone()])?;
    let mut order = Integer::from(1);
    loop {
        c.host.check_runtime_signals()?;
        let dimension = if increment_size {
            crate::raw_ops::binary(c, Arith::Add, &size, &Value::int(1))?
        } else {
            size.clone()
        };
        let eye = identity(c, dimension)?;
        let different = if let (Some(left), Some(right)) =
            (matrix_owner::get(&matrix), matrix_owner::get(&eye))
        {
            // The native matrix representation has structural entry equality;
            // runtime matrices must retain arbitrary __ne__ return values.
            left.0 != right.0
        } else {
            let different = c.host.rich_compare("!=", &matrix, &eye)?;
            c.host.truthy(&different)?
        };
        if !different {
            return Ok(Value::Int(order));
        }
        let next = attr::call(c, receiver, "matrix_form", vec![word.clone()])?;
        matrix = if let (Some(left), Some(right)) =
            (matrix_owner::get(&matrix), matrix_owner::get(&next))
        {
            // Canonical native matrices have no caller slots. Hosted matrices
            // still take their live in-place/reflected protocol below.
            if left.0.cols != right.0.rows {
                return Err(Error::Shape(format!(
                    "Matrix size mismatch: ({}, {}) * ({}, {}).",
                    left.0.rows, left.0.cols, right.0.rows, right.0.cols,
                ))
                .into());
            }
            matrix_owner::values::from_arc(std::sync::Arc::new((
                c.core.matrix_mul(&left.0, &right.0),
                left.1,
            )))
        } else {
            match c.host.inplace_operator("*", &matrix, &next)? {
                Some(value) => value,
                None => crate::raw_ops::binary(c, Arith::Mul, &matrix, &next)?,
            }
        };
        order = order.add(&Integer::from(1));
    }
}

/// Source G2 protocols with the initially reduced word retained (bug 30).
fn g2_order(c: &Ctx<'_>, receiver: &Value, word: &Value) -> Result<Value> {
    let iterator = c.host.iterator(word)?;
    let mut letters = Vec::new();
    while let Some(letter) = c.host.next_object(&iterator)? {
        letters.push(letter);
    }
    let original = Value::List(letters.into_iter().skip(1).step_by(3).collect());
    let mut reduced = attr::call(c, receiver, "delete_doubles", vec![original])?;
    // Unlike 1.14, the initial reduction must also become the counted word.
    let mut reflections = reduced.clone();
    loop {
        c.host.check_runtime_signals()?;
        let next = attr::call(c, receiver, "delete_doubles", vec![reduced.clone()])?;
        let different = c.host.rich_compare("!=", &next, &reduced)?;
        if !c.host.truthy(&different)? {
            break;
        }
        // Source calls the method again after the condition, not a cached next.
        reduced = attr::call(c, receiver, "delete_doubles", vec![reduced])?;
        reflections = reduced.clone();
    }
    if c.host.len_object(&reflections)? % 2 == 1 {
        return Ok(Value::int(2));
    }
    if c.host.len_object(&reflections)? == 0 {
        return Ok(Value::int(1));
    }
    if c.host.len_object(&reflections)? == 1 {
        return Ok(Value::int(2));
    }
    let pairs = c.host.len_object(&reflections)? / 2;
    if pairs == 0 {
        return Err(Error::ZeroDivision("float division by zero".into()).into());
    }
    let lcm = (6 * pairs as u128 / num_integer::gcd(pairs, 6) as u128) as f64;
    c.host.float_value(lcm / pairs as f64)
}

fn element_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let word = a.value(1);
    let child = attr::get(c, &receiver, "cartan_type")?;
    let rank = attr::call(c, &child, "rank", vec![])?;
    for name in ["A", "D", "E", "G", "F"] {
        if c.host.eq(&series(c, &receiver)?, &Value::str(name))? {
            if name == "G" {
                return g2_order(c, &receiver, &word);
            }
            let size = match name {
                "E" => Value::int(8),
                "F" => Value::int(4),
                _ => rank.clone(),
            };
            return matrix_order(c, &receiver, &word, size, name == "A");
        }
    }
    let current = series(c, &receiver)?;
    if slot::contains(
        c,
        &Value::Tuple(vec![Value::str("B"), Value::str("C")]),
        &current,
    )? {
        return matrix_order(c, &receiver, &word, rank, false);
    }
    Ok(Value::None)
}

crate::register_ops! { WEYLGROUP_ELEMENT_ORDER, }

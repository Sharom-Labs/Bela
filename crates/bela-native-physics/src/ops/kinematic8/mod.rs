//! Kinematic equations: common ordered algebra, no frame/profile conversion.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr, Func};
use bela_physics::kinematic_equations::KinematicTerm;
use bela_physics::kinematic_equations::kinematic_table;
#[allow(unused_imports)]
use bela_physics::prelude::*;

struct Term<'a, 'h> {
    c: &'a Ctx<'h>,
    value: Value,
}
impl<'a, 'h> Term<'a, 'h> {
    fn binary(&self, op: &str, rhs: &Self) -> Result<Self> {
        Ok(Self {
            c: self.c,
            value: super::control_factories7::arithmetic(self.c, op, &self.value, &rhs.value)?,
        })
    }
}
impl KinematicTerm for Term<'_, '_> {
    type Error = crate::NativeError;
    fn add(&self, rhs: &Self) -> Result<Self> {
        self.binary("+", rhs)
    }
    fn sub(&self, rhs: &Self) -> Result<Self> {
        self.binary("-", rhs)
    }
    fn mul(&self, rhs: &Self) -> Result<Self> {
        self.binary("*", rhs)
    }
    fn div(&self, rhs: &Self) -> Result<Self> {
        self.binary("/", rhs)
    }
    fn neg(&self) -> Result<Self> {
        let value = if let Some(expr) = super::control_factories7::ordinary(self.c, &self.value)? {
            Value::Expr(self.c.core.py_neg(&expr)?)
        } else if let Some(value) = self.c.host.unary_operator("-", &self.value)? {
            value
        } else {
            Value::Expr(self.c.core.py_neg(&self.c.sympify_expr(&self.value)?)?)
        };
        Ok(Self { c: self.c, value })
    }
}
fn item(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    c.host.item_object(c, value, &Value::int(index))
}
fn function(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    if name == "diff" {
        let function = c.host.module_operation("sympy_bela.sympy", name)?;
        if matches!(function, Value::Builtin("diff")) {
            let op = crate::method_dispatch::operation("diff")
                .ok_or_else(|| Error::Unsupported("missing derivative kernel".into()))?;
            let args = crate::bind(op, args, Vec::<(&str, Value)>::new())?;
            return op.run(c, &args);
        }
        return c.host.call_object(&function, args);
    }
    let func = if name == "sin" { Func::Sin } else { Func::Cos };
    let function = c
        .host
        .module_value("sympy_bela.sympy", name, Value::Class(name.into()))?;
    if matches!(&function,Value::Class(n) if n.as_ref()==name)
        || c.host.builtin_function(&function) == Some(func)
    {
        return Ok(Value::Expr(
            c.core.func(func, &[c.sympify_expr(&args[0])?])?,
        ));
    }
    c.host.call_object(&function, args)
}
fn kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let speeds = a.value(0);
    let coords = a.value(1);
    let kind = a.value(2);
    let order = c
        .host
        .to_str(&a.value(3))?
        .chars()
        .map(|x| match x {
            'X' | 'x' => '1',
            'Y' | 'y' => '2',
            'Z' | 'z' => '3',
            x => x,
        })
        .collect::<String>();
    let kind = if let Value::Str(s) = &kind {
        Value::str(&s.to_lowercase())
    } else {
        c.host.call_method(&kind, "lower", vec![], vec![])?
    };
    let is_sequence = |v: &Value| -> Result<bool> {
        Ok(matches!(v, Value::List(_) | Value::Tuple(_))
            || c.host.instance_of(v, &Value::Class("list".into()))?
            || c.host.instance_of(v, &Value::Class("tuple".into()))?)
    };
    if !is_sequence(&speeds)? {
        return Err(Error::Type("Need to supply speeds in a list".into()).into());
    }
    if crate::context::readers::len(c, &speeds)? != 3 {
        return Err(Error::Type("Need to supply 3 body-fixed speeds".into()).into());
    }
    if !is_sequence(&coords)? {
        return Err(Error::Type("Need to supply coordinates in a list".into()).into());
    }
    let dynamics = c.host.module_value(
        "sympy.physics.vector.functions",
        "dynamicsymbols",
        Value::None,
    )?;
    let time = if dynamics.is_none() {
        Value::Expr(c.core.symbol("t"))
    } else {
        c.host.borrow_attr(&dynamics, "_t")?
    };
    let body = c.host.eq(&kind, &Value::str("body"))?;
    let space = if body {
        false
    } else {
        c.host.eq(&kind, &Value::str("space"))?
    };
    let term = |value| Term { c, value };
    if body || space {
        if ![
            "123", "231", "312", "132", "213", "321", "121", "131", "212", "232", "313", "323",
            "1", "2", "3", "",
        ]
        .contains(&order.as_str())
        {
            return Err(Error::InvalidArgument("Not an acceptable rotation order".into()).into());
        }
        if crate::context::readers::len(c, &coords)? != 3 {
            return Err(
                Error::InvalidArgument("Need 3 coordinates for body or space".into()).into(),
            );
        }
        let w = [
            item(c, &speeds, 0)?,
            item(c, &speeds, 1)?,
            item(c, &speeds, 2)?,
        ];
        if c.host.eq(&w[0], &w[1])?
            && c.host.eq(&w[1], &w[2])?
            && c.host.eq(&w[2], &Value::int(0))?
        {
            return Ok(Value::List(vec![Value::Expr(c.core.zero()); 3]));
        }
        let mut values = Vec::new();
        for name in ["diff", "sin", "cos"] {
            let mut row = Vec::new();
            for index in 0..3 {
                let mut args = vec![item(c, &coords, index)?];
                if name == "diff" {
                    args.push(time.clone());
                }
                row.push(term(function(c, name, args)?));
            }
            values.push(<[Term<'_, '_>; 3]>::try_from(row).ok().unwrap());
        }
        let result = kinematic_table(
            &w.map(term),
            &values[0],
            &values[1],
            &values[2],
            if body { "body" } else { "space" },
            &order,
        )?;
        return Ok(result
            .map(|row| Value::List(row.into_iter().map(|x| x.value).collect()))
            .unwrap_or(Value::None));
    }
    if !c.host.eq(&kind, &Value::str("quaternion"))? {
        return Err(Error::InvalidArgument(
            "Not an approved rotation type for this function".into(),
        )
        .into());
    }
    if !order.is_empty() {
        return Err(
            Error::InvalidArgument("Cannot have rotation order for quaternion".into()).into(),
        );
    }
    if crate::context::readers::len(c, &coords)? != 4 {
        return Err(Error::InvalidArgument("Need 4 coordinates for quaternion".into()).into());
    }
    let q = [
        item(c, &coords, 0)?,
        item(c, &coords, 1)?,
        item(c, &coords, 2)?,
        item(c, &coords, 3)?,
    ];
    if matches!(speeds, Value::Tuple(_))
        || c.host.instance_of(&speeds, &Value::Class("tuple".into()))?
    {
        return Err(
            Error::Type("can only concatenate tuple (not \"list\") to tuple".into()).into(),
        );
    }
    let q = q
        .into_iter()
        .map(|v| c.sympify_expr(&v))
        .collect::<Result<Vec<Expr>>>()?;
    let w = (0..3)
        .map(|i| c.sympify_expr(&item(c, &speeds, i)?))
        .collect::<Result<Vec<Expr>>>()?;
    let derivatives = [1, 2, 3, 0]
        .into_iter()
        .map(|index| {
            let d = function(c, "diff", vec![Value::Expr(q[index].clone()), time.clone()])?;
            c.sympify_expr(&d)
        })
        .collect::<Result<Vec<_>>>()?;
    let q: [Expr; 4] = q.try_into().ok().unwrap();
    let w: [Expr; 3] = w.try_into().ok().unwrap();
    let derivatives: [Expr; 4] = derivatives.try_into().ok().unwrap();
    Ok(Value::List(
        c.core
            .vector_quaternion_equations(&w, &q, &derivatives)?
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
pub static KINEMATIC_EQUATIONS: Op = Op::function(
    "kinematic_equations",
    "sympy.physics.vector.functions.kinematic_equations",
    &[
        pos("speeds", Ty::Any),
        pos("coords", Ty::Any),
        pos("rot_type", Ty::Any),
        opt("rot_order", Ty::Any, Lit::Str("")),
    ],
    Ty::Any,
    kernel,
)
.borrow_objects();
crate::register_ops! { KINEMATIC_EQUATIONS, }

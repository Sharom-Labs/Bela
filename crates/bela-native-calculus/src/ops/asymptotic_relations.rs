//! The held, non-Boolean native view of an asymptotic comparison.
use std::sync::Arc;

use bela_core::{Error, Expr};
use bela_series::asymptotic::relations::{Decision, Relation};

use crate::op::{Ty, kwonly_required, pos, posonly};
use crate::payload::{
    Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Args, Ctx, Op, Result, Value};

#[derive(Debug)]
pub struct AsymptoticRelation {
    relation: Relation,
    left: Expr,
    right: Expr,
    name: &'static str,
}

/// The displayed operands, with the right operand inside O(...) for Big O.
pub enum Notation<'a> {
    Infix(&'a Expr, &'static str, &'static str, &'a Expr),
    BigO(&'a Expr, &'a Expr),
}

impl AsymptoticRelation {
    pub(super) fn comparison(&self) -> (Relation, &Expr, &Expr) {
        (self.relation, &self.left, &self.right)
    }

    pub fn notation(&self) -> Notation<'_> {
        let (a, b) = (&self.left, &self.right);
        match self.relation {
            Relation::Less => Notation::Infix(a, "≪", r"\ll", b),
            Relation::AtMost => Notation::BigO(a, b),
            Relation::Same => Notation::Infix(a, "≍", r"\asymp", b),
            Relation::Equivalent => Notation::Infix(a, "~", r"\sim", b),
            Relation::AtLeast => Notation::BigO(b, a),
            Relation::Greater => Notation::Infix(a, "≫", r"\gg", b),
        }
    }
}

fn value(p: &Payload) -> &AsymptoticRelation {
    RELATION.borrow(p).expect("asymptotic relation descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    let relation = value(p);
    Ok(format!(
        "({}).{}({})",
        bela_core::display::to_str(&relation.left),
        relation.name,
        bela_core::display::to_str(&relation.right)
    ))
}

fn no_truth(_: &Payload) -> Result<bool> {
    Err(Error::Type(
        "an asymptotic relation is a regime, not a truth value; use in_limit(x, to=...)".into(),
    )
    .into())
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "AsymptoticRelation",
    class: |_| None,
    identity: |p| Some(value(p) as *const AsymptoticRelation as usize),
    c_kind: |_| 185, // BELA_VAL_SHARED: no new C enum or entry point.
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: Some(|p, _| no_truth(p)),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static RELATION: PayloadType<AsymptoticRelation> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.AsymptoticRelation",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(value(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(no_truth),
    context: |p, c| {
        c.check(&value(p).left)?;
        Ok(c.check(&value(p).right)?)
    },
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("AsymptoticRelation"),
});

fn construct(c: &Ctx<'_>, args: &Args, relation: Relation, name: &'static str) -> Result<Value> {
    let left = args.expr(c, 0)?;
    let right = args.expr(c, 1)?;
    for operand in [&left, &right] {
        c.core.check(operand)?;
        if !bela_core::build::logic::is_expr(operand)
            || bela_matrices::is_matrix(operand)
            || bela_matrices::expressions::is_matrix_expr(operand)
        {
            return Err(Error::Type("asymptotic relations need scalar expressions".into()).into());
        }
    }
    Ok(RELATION.value(Arc::new(AsymptoticRelation {
        relation,
        left,
        right,
        name,
    })))
}

macro_rules! relation {
    ($id:ident, $kind:ident, $name:literal) => {
        pub static $id: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.Expression.", $name),
            &[posonly("expression", Ty::Basic), pos("other", Ty::Basic)],
            Ty::Any,
            |c, a| construct(c, a, Relation::$kind, $name),
        );
    };
}

relation!(MUCH_LESS, Less, "much_less_than");
relation!(AT_MOST, AtMost, "at_most_order_of");
relation!(SAME, Same, "same_order_as");
relation!(EQUIVALENT, Equivalent, "asymptotic_to");
relation!(AT_LEAST, AtLeast, "at_least_order_of");
relation!(MUCH_GREATER, Greater, "much_greater_than");

pub static IN_LIMIT: Op = Op::method(
    "AsymptoticRelation.in_limit",
    "sympy_bela.ext.native.AsymptoticRelation.in_limit",
    "AsymptoticRelation",
    &[
        posonly("self", Ty::Any),
        pos("x", Ty::Basic),
        kwonly_required("to", Ty::Basic),
    ],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        let regime = RELATION
            .get(&value)
            .ok_or_else(|| Error::Type("in_limit expects an asymptotic relation".into()))?;
        let x = a.expr(c, 1)?;
        let to = a.expr(c, 2)?;
        if !matches!(x.node(), bela_core::Node::Symbol(_)) {
            return Err(Error::Type("in_limit needs a symbol for x".into()).into());
        }
        c.core.check(&regime.left)?;
        c.core.check(&regime.right)?;
        c.core.check(&x)?;
        c.core.check(&to)?;
        Ok(
            match regime
                .relation
                .in_limit(c.core, &regime.left, &regime.right, &x, &to)
            {
                Decision::True => Value::Bool(true),
                Decision::False => Value::Bool(false),
                Decision::Undecided => Value::None,
                Decision::Conditional {
                    when_true,
                    when_false,
                } => Value::Dict(vec![
                    (Value::str("when_true"), Value::Expr(when_true)),
                    (Value::str("when_false"), Value::Expr(when_false)),
                ]),
            },
        )
    },
);

crate::register_ops! { MUCH_LESS, AT_MOST, SAME, EQUIVALENT, AT_LEAST, MUCH_GREATER, IN_LIMIT }

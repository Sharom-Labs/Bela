//! `operatorset.py`: the eigenstates of operators (`operators_to_state`)
//! and the operators of eigenstates (`state_to_operators`), by the
//! `state_mapping` between the built-in classes.
#[allow(unused_imports)]
use crate::prelude::*;

use super::qexpr::{class_of, is_not_implemented};
use super::registry::{QArg, QRole, class_info, info};
use crate::error::Error;
use crate::opaque::OpaqueClass;
use crate::{Context, Expr, Node, Result};

/// `state_mapping`: an eigenstate class and its operator classes (a set
/// when there are several).
const STATE_MAPPING: &[(QRole, &[QRole], bool)] = &[
    (QRole::JxKet, &[QRole::J2Op, QRole::JxOp], true),
    (QRole::JyKet, &[QRole::J2Op, QRole::JyOp], true),
    (QRole::JzKet, &[QRole::J2Op, QRole::JzOp], true),
    (QRole::Ket, &[QRole::Operator], false),
    (
        QRole::PositionKet3D,
        &[QRole::XOp, QRole::YOp, QRole::ZOp],
        true,
    ),
    (QRole::PxKet, &[QRole::PxOp], false),
    (QRole::XKet, &[QRole::XOp], false),
];

/// The built-in class a class is (not a subclass of one).
fn exact_role(c: &OpaqueClass) -> Option<QRole> {
    let i = class_info(c)?;
    i.is_builtin().then(|| i.role())
}

fn class_is(c: &OpaqueClass, r: QRole) -> bool {
    class_info(c).is_some_and(|i| i.is(r))
}

fn class_of_expr(e: &Expr) -> Option<OpaqueClass> {
    match e.node() {
        Node::Opaque(c, _) => Some(c.clone()),
        _ => None,
    }
}

fn is_instance(a: &QArg, r: QRole) -> bool {
    a.expr().is_some_and(|e| super::registry::is(e, r))
}

fn not_a_class() -> Error {
    Error::Type("issubclass() arg 1 must be a class".into())
}

/// The state of a set of operator classes (`op_mapping[frozenset(ops)]`).
fn state_of_set(roles: &[QRole]) -> Option<QRole> {
    STATE_MAPPING.iter().find_map(|(s, ops, set)| {
        (*set && ops.len() == roles.len() && ops.iter().all(|r| roles.contains(r))).then_some(*s)
    })
}

/// The state of a single operator class (`op_mapping[op]`).
fn state_of_one(r: QRole) -> Option<QRole> {
    STATE_MAPPING
        .iter()
        .find_map(|(s, ops, set)| (!*set && ops[0] == r).then_some(*s))
}

/// `state_mapping[state]`, as a set of classes or a class.
fn ops_of(state: QRole) -> Option<Result<QArg>> {
    let (_, ops, set) = STATE_MAPPING.iter().find(|(s, _, _)| *s == state)?;
    Some((|| {
        let classes = ops
            .iter()
            .map(|r| class_of(*r).map(QArg::Class))
            .collect::<Result<Vec<_>>>()?;
        Ok(if *set {
            QArg::Set(classes)
        } else {
            classes.into_iter().next().unwrap()
        })
    })())
}

/// The label of an operator as a string (`str(arg.label[0])`).
fn label0(c: &Context, e: &Expr) -> Result<String> {
    let l = c.q_label(e)?;
    let first = l
        .first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    Ok(crate::display::to_str(first))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumOperatorsetContext {
    /// `operators_to_state(operators)`.
    fn operators_to_state_full(&self, operators: &QArg) -> Result<QArg>;
    /// `state_to_operators(state)`.
    fn state_to_operators(&self, state: &QArg) -> Result<QArg>;
}

impl QuantumOperatorsetContext for crate::Context {
    fn operators_to_state_full(&self, operators: &QArg) -> Result<QArg> {
        let is_op_class = |c: &OpaqueClass| class_is(c, QRole::Operator);
        match operators {
            QArg::Set(items) => {
                for s in items {
                    let ok = match s {
                        QArg::Expr(_) => is_instance(s, QRole::Operator),
                        QArg::Class(c) => is_op_class(c),
                        _ => return Err(not_a_class()),
                    };
                    if !ok {
                        return Err(Error::NotImplemented("Set is not all Operators!".into()));
                    }
                }
                let classes: Option<Vec<QRole>> = items
                    .iter()
                    .map(|s| match s {
                        QArg::Class(c) => exact_role(c),
                        _ => None,
                    })
                    .collect();
                if let Some(state) = classes.as_deref().and_then(state_of_set) {
                    let made = (|| -> Result<QArg> {
                        let mut inst = vec![];
                        for s in items {
                            if let QArg::Class(c) = s {
                                inst.push(QArg::Expr(self.q_new(c, vec![])?));
                            }
                        }
                        self.get_state(state, &QArg::Set(inst))
                    })();
                    return match made {
                        Err(err) if is_not_implemented(&err) => Ok(QArg::Class(class_of(state)?)),
                        r => r,
                    };
                }
                let types: Option<Vec<QRole>> = items
                    .iter()
                    .map(|s| {
                        s.expr()
                            .and_then(class_of_expr)
                            .and_then(|c| exact_role(&c))
                    })
                    .collect();
                match types.as_deref().and_then(state_of_set) {
                    Some(state) => self.get_state(state, operators),
                    None => Ok(QArg::None),
                }
            }
            QArg::Expr(e) if is_instance(operators, QRole::Operator) => {
                let c = class_of_expr(e).unwrap();
                match exact_role(&c).and_then(state_of_one) {
                    Some(state) => self.get_state(state, operators),
                    None => Ok(QArg::None),
                }
            }
            QArg::Class(c) if is_op_class(c) => match exact_role(c).and_then(state_of_one) {
                Some(state) => {
                    let made = self
                        .q_new(c, vec![])
                        .and_then(|op| self.get_state(state, &QArg::Expr(op)));
                    match made {
                        Err(err) if is_not_implemented(&err) => Ok(QArg::Class(class_of(state)?)),
                        r => r,
                    }
                }
                None => Ok(QArg::None),
            },
            QArg::Class(_) => Err(Error::NotImplemented(
                "Argument is not an Operator or a set!".into(),
            )),
            _ => Err(not_a_class()),
        }
    }
    fn state_to_operators(&self, state: &QArg) -> Result<QArg> {
        let valid = match state {
            QArg::Expr(_) => is_instance(state, QRole::StateBase),
            QArg::Class(c) => class_is(c, QRole::StateBase),
            _ => return Err(not_a_class()),
        };
        if !valid {
            if matches!(state, QArg::Expr(_)) {
                return Err(not_a_class());
            }
            return Err(Error::NotImplemented("Argument is not a state!".into()));
        }
        let fallback = |r: Result<QArg>, mapped: QArg| match r {
            Err(err) if is_not_implemented(&err) || matches!(err, Error::Type(_)) => Ok(mapped),
            r => r,
        };
        let ret = match state {
            QArg::Class(c) if exact_role(c).and_then(ops_of).is_some() => {
                let mapped = ops_of(exact_role(c).unwrap()).unwrap()?;
                let inst = self.opset_default(c)?;
                fallback(self.get_ops(&inst, &mapped), mapped)?
            }
            QArg::Expr(e)
                if class_of_expr(e)
                    .and_then(|c| exact_role(&c))
                    .and_then(ops_of)
                    .is_some() =>
            {
                let r = exact_role(&class_of_expr(e).unwrap()).unwrap();
                let mapped = ops_of(r).unwrap()?;
                self.get_ops(state, &mapped)?
            }
            QArg::Expr(e) => {
                let i = info(e).unwrap();
                if !i.is(QRole::BraBase) {
                    return Err(not_a_class());
                }
                let dual = self.q_dual_class(&i)?;
                match exact_role(&dual).and_then(ops_of) {
                    Some(m) => self.get_ops(state, &m?)?,
                    None => return Err(not_a_class()),
                }
            }
            QArg::Class(c) if class_is(c, QRole::BraBase) => {
                let i = class_info(c).unwrap();
                let dual = self.q_dual_class(&i)?;
                match exact_role(&dual).and_then(ops_of) {
                    Some(m) => {
                        let mapped = m?;
                        let inst = self.opset_default(c)?;
                        fallback(self.get_ops(&inst, &mapped), mapped)?
                    }
                    None => QArg::None,
                }
            }
            _ => QArg::None,
        };
        // `_make_set(ret)`
        Ok(match ret {
            QArg::List(v) => QArg::Set(v),
            other => other,
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumOperatorsetContextInternal {
    /// `_make_default(cls)`.
    fn opset_default(&self, c: &OpaqueClass) -> Result<QArg>;
    /// `state_class._operators_to_state(ops)` of the built-in classes.
    fn operators_to_state_method(&self, state: QRole, ops: &QArg) -> Result<Expr>;
    /// `_get_state(state_class, ops)`.
    fn get_state(&self, state: QRole, ops: &QArg) -> Result<QArg>;
    /// `state_inst._state_to_operators(op_classes)` of the built-in
    /// classes (`NotImplementedError` from the others).
    fn state_to_operators_method(&self, state: &QArg, op_classes: &QArg) -> Result<QArg>;
    /// `_get_ops(state_inst, op_classes)`.
    fn get_ops(&self, state: &QArg, op_classes: &QArg) -> Result<QArg>;
    /// `operators_to_state` result as `get_basis` takes it (`None` as
    /// `Option::None`).
    fn operators_to_state_opt(&self, op: &QArg) -> Result<Option<QArg>>;
}

impl QuantumOperatorsetContextInternal for crate::Context {
    fn opset_default(&self, c: &OpaqueClass) -> Result<QArg> {
        self.make_default(c)
    }
    fn operators_to_state_method(&self, state: QRole, ops: &QArg) -> Result<Expr> {
        let target = match state {
            QRole::XKet | QRole::PxKet | QRole::PositionKet3D => state,
            _ => return Err(Error::NotImplemented(String::new())),
        };
        // `_lowercase_labels(ops)`
        let items: Vec<Expr> = match ops {
            QArg::Set(v) => v.iter().filter_map(|x| x.expr().cloned()).collect(),
            QArg::Expr(e) => vec![e.clone()],
            _ => return Err(Error::Attribute("label".into())),
        };
        let labels = items
            .iter()
            .map(|e| Ok(self.symbol(&label0(self, e)?.to_lowercase())))
            .collect::<Result<Vec<_>>>()?;
        self.q_new(&class_of(target)?, labels)
    }
    fn get_state(&self, state: QRole, ops: &QArg) -> Result<QArg> {
        match self.operators_to_state_method(state, ops) {
            Ok(e) => Ok(QArg::Expr(e)),
            Err(err) if is_not_implemented(&err) => self.opset_default(&class_of(state)?),
            Err(err) => Err(err),
        }
    }
    fn state_to_operators_method(&self, state: &QArg, op_classes: &QArg) -> Result<QArg> {
        let Some(e) = state.expr() else {
            // An unbound method called on the class.
            return Err(Error::Type(
                "_state_to_operators() missing 1 required positional argument: 'op_classes'".into(),
            ));
        };
        let i = info(e).ok_or_else(|| Error::NotImplemented(String::new()))?;
        // `BraBase._state_to_operators`: the dual's.
        let e = if i.is(QRole::BraBase) {
            self.q_dual(e)?
        } else {
            e.clone()
        };
        let i = info(&e).ok_or_else(|| Error::NotImplemented(String::new()))?;
        if !(i.is(QRole::XKet) || i.is(QRole::PxKet) || i.is(QRole::PositionState3D)) {
            return Err(Error::NotImplemented(String::new()));
        }
        // `op_class.__new__(op_class, *_uppercase_labels(self))`
        let s = label0(self, &e)?;
        let mut chars = s.chars();
        let upper = match chars.next() {
            Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
            None => return Err(Error::Index("string index out of range".into())),
        };
        match op_classes {
            QArg::Class(c) => Ok(QArg::Expr(self.q_new(c, vec![self.symbol(&upper)])?)),
            // `set.__new__(set, *labels)`
            QArg::Set(_) => Err(Error::Type(format!(
                "set.__new__({upper}): {upper} is not a type object (set)"
            ))),
            _ => Err(Error::Type("op_class is not a class".into())),
        }
    }
    fn get_ops(&self, state: &QArg, op_classes: &QArg) -> Result<QArg> {
        match self.state_to_operators_method(state, op_classes) {
            Err(err) if is_not_implemented(&err) => match op_classes {
                QArg::Set(v) | QArg::List(v) => Ok(QArg::List(
                    v.iter()
                        .map(|x| match x {
                            QArg::Class(c) => self.opset_default(c),
                            other => Ok(other.clone()),
                        })
                        .collect::<Result<Vec<_>>>()?,
                )),
                QArg::Class(c) => self.opset_default(c),
                other => Ok(other.clone()),
            },
            r => r,
        }
    }
    fn operators_to_state_opt(&self, op: &QArg) -> Result<Option<QArg>> {
        match self.operators_to_state_full(op)? {
            QArg::None => Ok(None),
            other => Ok(Some(other)),
        }
    }
}

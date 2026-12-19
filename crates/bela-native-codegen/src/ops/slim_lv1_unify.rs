//! Runtime-neutral term codec for the engine unifier. Runtime constructors
//! below only assemble immutable Compound/Variable fields; native callers
//! assemble the same fields in ordinary engine instances.
use crate::object::{attr, base, class::{ClassSpec, Layout, Property, Shape}, compare, instance, iter};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Ctx, Result, Value};
use bela_unify::{Host, Node, Subst, Unifier};

fn field<const I: usize>(_c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let state = instance::of(value).ok_or_else(|| bela_core::Error::Type("expected a unification term".into()))?;
    instance::slot(&state, I)?.ok_or_else(|| bela_core::Error::Attribute("uninitialized term field".into()).into())
}
macro_rules! term_class {
    ($spec:ident, $shape:ident, $name:literal, $(($field:literal, $index:literal)),+) => {
        pub static $spec: ClassSpec = ClassSpec {
            key: concat!("sympy.unify.core.", $name), name: $name, module: "sympy.unify.core",
            properties: &[$(Property { name: $field, get: field::<$index>, set: None }),+], methods: &[],
        };
        static $shape: Shape = Shape { class: &$spec, mro: &[], layout: Layout::Slots { names: &[$(concat!("_", $field)),+], dict: false } };
    };
}
term_class!(COMPOUND, COMPOUND_SHAPE, "Compound", ("op", 0), ("args", 1));
term_class!(VARIABLE, VARIABLE_SHAPE, "Variable", ("arg", 0));
term_class!(CONDVARIABLE, CONDVARIABLE_SHAPE, "CondVariable", ("arg", 0), ("valid", 1));

fn class(c: &Ctx<'_>, spec: &'static ClassSpec) -> Result<Value> {
    // These are the original PyO3 term types, not rebindable public aliases.
    // Constructing one only adapts immutable fields; native callers use slots.
    base::global_value(c, "sympy_bela._sympy_bela.unify.core", spec.name, Value::None)
}
fn is(c: &Ctx<'_>, value: &Value, spec: &'static ClassSpec) -> Result<bool> {
    if let Some(state) = instance::of(value) {
        // Native term identity is already authoritative. Do not publish an
        // unrelated Compound solely to ask a runtime if it is a Variable.
        return Ok(std::ptr::eq(instance::spec(&state)?, spec));
    }
    if matches!(value, Value::Tuple(_) | Value::List(_) | Value::Dict(_) | Value::Set(_) | Value::FrozenSet(_)) { return Ok(false); }
    let cls = class(c, spec)?;
    if cls.is_none() { Ok(false) } else { c.host.instance_of(value, &cls) }
}
fn assemble(c: &Ctx<'_>, spec: &'static ClassSpec, fields: Vec<(&str, Value)>) -> Result<Value> {
    let cls = class(c, spec)?;
    if !cls.is_none() {
        return base::construct(c, &cls, fields.into_iter().map(|(_, v)| v).collect(), vec![]);
    }
    native_term(spec, fields)
}
fn native_term(spec: &'static ClassSpec, fields: Vec<(&str, Value)>) -> Result<Value> {
    let state = instance::new(spec, spec.identity());
    for (index, (_, field)) in fields.into_iter().enumerate() { instance::set_slot(&state, index, Some(field))?; }
    Ok(Value::Shared(state.object()))
}
fn native_owned(value: &Value) -> Result<bool> {
    match instance::of(value) {
        Some(state) => Ok(instance::view(&state)?.is_none()),
        None => Ok(false),
    }
}
fn wild(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    if is(c, value, &VARIABLE)? || is(c, value, &CONDVARIABLE)? {
        Ok(Some(attr::get(c, value, "arg")?))
    } else { Ok(None) }
}
fn sequence(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    match value {
        Value::Tuple(values) | Value::List(values) => Ok(Some(values.clone())),
        _ => c.host.exact_unpack_items(value),
    }
}
fn seq_like(c: &Ctx<'_>, values: Vec<Value>, like: Option<&Value>) -> Result<Value> {
    let Some(like) = like else { return Ok(Value::Tuple(values)); };
    if matches!(like, Value::Tuple(_)) { return Ok(Value::Tuple(values)); }
    if matches!(like, Value::List(_)) { return Ok(Value::List(values)); }
    if c.host.exact_tuple_items(like)?.is_some() { return Ok(Value::Tuple(values)); }
    if c.host.exact_unpack_items(like)?.is_some() { return Ok(Value::List(values)); }
    let cls = c.host.class_of(like)?;
    base::construct(c, &cls, vec![Value::List(values)], vec![])
}

#[derive(Clone)]
pub enum Policy { Fns { assoc: Option<Value>, comm: Option<Value> }, Sympy }
struct TermHost<'a, 'h> { c: &'a Ctx<'h>, policy: &'a Policy, native: bool }
impl Host for TermHost<'_, '_> {
    type Term = Value;
    type Error = crate::NativeError;
    fn node(&self, t: &Value) -> Result<Node<Value>> {
        let c = self.c;
        if is(c, t, &COMPOUND)? {
            return Ok(Node::Compound { op: attr::get(c, t, "op")?, args: attr::get(c, t, "args")? });
        }
        if is(c, t, &VARIABLE)? { return Ok(Node::Var); }
        if is(c, t, &CONDVARIABLE)? { return Ok(Node::CondVar); }
        Ok(sequence(c, t)?.map(Node::Seq).unwrap_or(Node::Leaf))
    }
    fn eq(&self, a: &Value, b: &Value) -> Result<bool> {
        let c = self.c;
        let (x, y) = (wild(c, a)?, wild(c, b)?);
        let native = |value: &Value| -> Result<bool> {
            match instance::of(value) {
                Some(state) => Ok(instance::view(&state)?.is_none()),
                None => Ok(false),
            }
        };
        match (x, y) {
            (Some(x), Some(y)) => return compare::equal(c, &x, &y),
            (Some(_), None) | (None, Some(_)) if native(a)? || native(b)? => return Ok(false),
            _ => {}
        }
        let a_compound = is(c, a, &COMPOUND)?;
        let b_compound = is(c, b, &COMPOUND)?;
        if a_compound != b_compound && (native(a)? || native(b)?) { return Ok(false); }
        // Source term classes own their Python protocol dunders. Native
        // compounds compare their field values by the identical order.
        if instance::of(a).is_some() && instance::of(b).is_some() && a_compound && b_compound && (native(a)? || native(b)?) {
            if !compare::equal(c, &attr::get(c, a, "op")?, &attr::get(c, b, "op")?)? { return Ok(false); }
            let (left, right) = (attr::get(c, a, "args")?, attr::get(c, b, "args")?);
            if !c.host.same_object(&c.host.class_of(&left)?, &c.host.class_of(&right)?) { return Ok(false); }
            let (left, right) = (iter::items(c, &left)?, iter::items(c, &right)?);
            if left.len() != right.len() { return Ok(false); }
            for (left, right) in left.iter().zip(&right) {
                if !self.eq(left, right)? { return Ok(false); }
            }
            return Ok(true);
        }
        compare::equal(c, a, b)
    }
    fn valid(&self, var: &Value, x: &Value) -> Result<bool> {
        let f = attr::get(self.c, var, "valid")?;
        let result = base::construct(self.c, &f, vec![x.clone()], vec![])?;
        self.c.host.truthy(&result)
    }
    fn is_associative(&self, v: &Value) -> Result<bool> {
        match self.policy {
            Policy::Sympy => is_associative(self.c, v),
            Policy::Fns { assoc, .. } => predicate(self.c, assoc, v),
        }
    }
    fn is_commutative(&self, v: &Value) -> Result<bool> {
        match self.policy {
            Policy::Sympy => Ok(is_commutative(self.c, v)?.unwrap_or(false)),
            Policy::Fns { comm, .. } => predicate(self.c, comm, v),
        }
    }
    fn compound(&self, op: &Value, args: Vec<Value>, like: Option<&Value>) -> Result<Value> {
        let args = seq_like(self.c, args, like)?;
        let fields = vec![("op", op.clone()), ("args", args)];
        if self.native { native_term(&COMPOUND, fields) } else { assemble(self.c, &COMPOUND, fields) }
    }
}
fn predicate(c: &Ctx<'_>, f: &Option<Value>, v: &Value) -> Result<bool> {
    match f { Some(f) => { let v = base::construct(c, f, vec![v.clone()], vec![])?; c.host.truthy(&v) }, None => Ok(false) }
}
pub fn substitution(c: &Ctx<'_>, value: Option<&Value>, construct: bool, variables: Option<&Value>) -> Result<Subst<Value>> {
    let mut out = Vec::new();
    if let Some(v) = value.filter(|v| c.host.truthy(v).unwrap_or(false)) {
        let items = c.host.call_method(v, "items", vec![], vec![])?;
        let it = iter::of(c, &items)?;
        while let Some(pair) = c.host.next_item(&it)? {
            let pair = iter::items(c, &pair)?;
            let cvt = |v: &Value| if construct { deconstruct(c, v, variables) } else { Ok(v.clone()) };
            out.push((cvt(&pair[0])?, cvt(&pair[1])?));
        }
    }
    Ok(out)
}
pub fn stream(x: Value, y: Value, subst: Subst<Value>, policy: Policy, rebuild: bool) -> Value {
    // A lazy consumer supplies callbacks, not a new representation for the
    // producer's closed terms. Keep native fields native across that boundary.
    let native = native_owned(&x).unwrap_or(false) || native_owned(&y).unwrap_or(false);
    let mut engine = Unifier::new(x, y, subst);
    Value::iter(move || crate::iter_host::iter_ctx(|c| {
        let Some(subst) = engine.next(&TermHost { c, policy: &policy, native })? else { return Ok(None); };
        let mut out = Vec::new();
        for (k, v) in subst {
            out.push(if rebuild { (construct(c, &k)?, construct(c, &v)?) } else { (k, v) });
        }
        Ok(Some(Value::Dict(out)))
    }))
}
pub fn unifier(c: &Ctx<'_>, x: &Value, y: &Value, s: Option<&Value>, variables: Option<&Value>) -> Value {
    let start = || -> Result<Value> {
        let s = substitution(c, s, true, variables)?;
        Ok(stream(deconstruct(c, x, variables)?, deconstruct(c, y, variables)?, s, Policy::Sympy, true))
    };
    match start() {
        Ok(it) => it,
        Err(e) => { let mut error = Some(e); Value::iter(move || match error.take() { Some(e) => Err(e), None => Ok(None) }) }
    }
}
pub fn occurs(c: &Ctx<'_>, var: &Value, x: &Value) -> Result<bool> {
    bela_unify::occurs(&TermHost { c, policy: &Policy::Fns { assoc: None, comm: None }, native: false }, var, x)
}
pub fn unpack(c: &Ctx<'_>, x: &Value) -> Result<Value> {
    if is(c, x, &COMPOUND)? {
        let args = attr::get(c, x, "args")?;
        if crate::object::slot::len(c, &args)? == 1 { return crate::object::slot::get_item(c, &args, &Value::int(0)); }
    }
    Ok(x.clone())
}

fn subclass(c: &Ctx<'_>, op: &Value, module: &str, name: &str) -> Result<bool> {
    let cls = base::global_value(c, module, name, Value::Class(name.into()))?;
    if name == "AssocOp" && matches!(op, Value::Class(s) if matches!(&**s, "Add" | "Mul")) { return Ok(true); }
    c.host.subclass_of(op, &cls)
}
pub fn sympy_associative(c: &Ctx<'_>, op: &Value) -> Result<bool> {
    for (module, name) in [("sympy.core.operations", "AssocOp"), ("sympy.matrices", "MatAdd"), ("sympy.matrices", "MatMul"), ("sympy.sets", "Union"), ("sympy.sets", "Intersection"), ("sympy.sets", "FiniteSet")] {
        if module == "sympy.matrices" {
            let cls = base::global_value(c, module, name, Value::None).unwrap_or(Value::None);
            if !cls.is_none() && c.host.subclass_of(op, &cls)? { return Ok(true); }
        } else if subclass(c, op, module, name)? { return Ok(true); }
    }
    Ok(false)
}
pub fn sympy_commutative(c: &Ctx<'_>, op: &Value) -> Result<bool> {
    for (module, name) in [("sympy.core", "Add"), ("sympy.matrices", "MatAdd"), ("sympy.sets", "Union"), ("sympy.sets", "Intersection"), ("sympy.sets", "FiniteSet")] {
        if module == "sympy.matrices" {
            let cls = base::global_value(c, module, name, Value::None).unwrap_or(Value::None);
            if !cls.is_none() && c.host.subclass_of(op, &cls)? { return Ok(true); }
        } else if subclass(c, op, module, name)? { return Ok(true); }
    }
    Ok(false)
}
pub fn is_associative(c: &Ctx<'_>, x: &Value) -> Result<bool> {
    if !is(c, x, &COMPOUND)? { return Ok(false); }
    sympy_associative(c, &attr::get(c, x, "op")?)
}
pub fn is_commutative(c: &Ctx<'_>, x: &Value) -> Result<Option<bool>> {
    if !is(c, x, &COMPOUND)? { return Ok(Some(false)); }
    let op = attr::get(c, x, "op")?;
    if sympy_commutative(c, &op)? { return Ok(Some(true)); }
    if !subclass(c, &op, "sympy.core", "Mul")? { return Ok(None); }
    let args = iter::of(c, &attr::get(c, x, "args")?)?;
    while let Some(arg) = c.host.next_item(&args)? {
        let arg = construct(c, &arg)?;
        if !c.host.truthy(&attr::get(c, &arg, "is_commutative")?)? { return Ok(Some(false)); }
    }
    Ok(Some(true))
}
pub fn match_type(c: &Ctx<'_>, typ: &Value, x: &Value) -> Result<bool> {
    if c.host.instance_of(x, typ)? { return Ok(true); }
    if is(c, x, &COMPOUND)? { return c.host.subclass_of(&attr::get(c, x, "op")?, typ); }
    Ok(false)
}
pub fn deconstruct(c: &Ctx<'_>, s: &Value, variables: Option<&Value>) -> Result<Value> {
    if let Some(vs) = variables {
        if crate::object::slot::contains(c, vs, s)? { return assemble(c, &VARIABLE, vec![("arg", s.clone())]); }
    }
    if wild(c, s)?.is_some() { return Ok(s.clone()); }
    let basic = base::global_value(c, "sympy.core", "Basic", Value::Class("Basic".into()))?;
    if !c.host.instance_of(s, &basic)? || c.host.truthy(&attr::get(c, s, "is_Atom")?)? { return Ok(s.clone()); }
    let mut args = Vec::new();
    let it = iter::of(c, &attr::get(c, s, "args")?)?;
    while let Some(arg) = c.host.next_item(&it)? { args.push(deconstruct(c, &arg, variables)?); }
    assemble(c, &COMPOUND, vec![("op", c.host.class_of(s)?), ("args", Value::Tuple(args))])
}
pub fn construct(c: &Ctx<'_>, t: &Value) -> Result<Value> {
    if let Some(arg) = wild(c, t)? { return Ok(arg); }
    if !is(c, t, &COMPOUND)? { return Ok(t.clone()); }
    let op = attr::get(c, t, "op")?;
    let it = iter::of(c, &attr::get(c, t, "args")?)?;
    let mut args = Vec::new();
    while let Some(arg) = c.host.next_item(&it)? { args.push(construct(c, &arg)?); }
    for (module, name) in [("sympy.core.operations", "AssocOp"), ("sympy.core", "Pow"), ("sympy.sets", "FiniteSet")] {
        if subclass(c, &op, module, name)? {
            return base::construct(c, &op, args, vec![("evaluate".into(), Value::Bool(false))]);
        }
    }
    let matrix_expr = base::global_value(c, "sympy.matrices", "MatrixExpr", Value::None).unwrap_or(Value::None);
    if !matrix_expr.is_none() && c.host.subclass_of(&op, &matrix_expr)? {
        let mut all = vec![op]; all.extend(args);
        return base::call_on_class(c, base::Base::Named("sympy.core", "Basic"), "__new__", all, vec![]);
    }
    base::construct(c, &op, args, vec![])
}
pub fn rebuild(c: &Ctx<'_>, s: &Value) -> Result<Value> { construct(c, &deconstruct(c, s, None)?) }

pub static CORE_UNIFY: Op = Op::function("unify.core.unify", "sympy.unify.core.unify",
    &[pos("x", Ty::Any), pos("y", Ty::Any), opt("s", Ty::Any, Lit::None), varkw("fns")], Ty::Any,
    |c, a| {
        let callback = |name: &str| a.varkw.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).filter(|v| !v.is_none());
        Ok(stream(a.value(0), a.value(1), substitution(c, Some(&a.value(2)), false, None)?, Policy::Fns { assoc: callback("is_associative"), comm: callback("is_commutative") }, false))
    }).borrow_objects();
pub static OCCURS: Op = Op::function("unify.occur_check", "sympy.unify.core.occur_check", &[pos("var", Ty::Any), pos("x", Ty::Any)], Ty::Truthy,
    |c, a| Ok(Value::Bool(occurs(c, &a.value(0), &a.value(1))?))).borrow_objects();
pub static UNPACK: Op = Op::function("unify.unpack", "sympy.unify.core.unpack", &[pos("x", Ty::Any)], Ty::Any, |c, a| unpack(c, &a.value(0))).borrow_objects();
pub static DECONSTRUCT: Op = Op::function("unify.deconstruct", "sympy.unify.usympy.deconstruct", &[pos("s", Ty::Any), opt("variables", Ty::Any, Lit::EmptyTuple)], Ty::Any,
    |c, a| deconstruct(c, &a.value(0), Some(&a.value(1)))).borrow_objects();
pub static CONSTRUCT: Op = Op::function("unify.construct", "sympy.unify.usympy.construct", &[pos("t", Ty::Any)], Ty::Any, |c, a| construct(c, &a.value(0))).borrow_objects();
pub static REBUILD: Op = Op::function("unify.rebuild", "sympy.unify.usympy.rebuild", &[pos("s", Ty::Any)], Ty::Any, |c, a| rebuild(c, &a.value(0))).borrow_objects();
pub static UNIFY: Op = Op::function("unify.usympy.unify", "sympy.unify.usympy.unify", &[pos("x", Ty::Any), pos("y", Ty::Any), opt("s", Ty::Any, Lit::None), opt("variables", Ty::Any, Lit::EmptyTuple), varkw("kwargs")], Ty::Any,
    |c, a| Ok(unifier(c, &a.value(0), &a.value(1), Some(&a.value(2)), Some(&a.value(3))))).borrow_objects();
pub static ASSOCIATIVE: Op = Op::function("unify.sympy_associative", "sympy.unify.usympy.sympy_associative", &[pos("op", Ty::Any)], Ty::Truthy,
    |c, a| Ok(Value::Bool(sympy_associative(c, &a.value(0))?))).borrow_objects();
pub static COMMUTATIVE: Op = Op::function("unify.sympy_commutative", "sympy.unify.usympy.sympy_commutative", &[pos("op", Ty::Any)], Ty::Truthy,
    |c, a| Ok(Value::Bool(sympy_commutative(c, &a.value(0))?))).borrow_objects();
pub static IS_ASSOCIATIVE: Op = Op::function("unify.is_associative", "sympy.unify.usympy.is_associative", &[pos("x", Ty::Any)], Ty::Truthy,
    |c, a| Ok(Value::Bool(is_associative(c, &a.value(0))?))).borrow_objects();
pub static IS_COMMUTATIVE: Op = Op::function("unify.is_commutative", "sympy.unify.usympy.is_commutative", &[pos("x", Ty::Any)], Ty::Any,
    |c, a| Ok(is_commutative(c, &a.value(0))?.map(Value::Bool).unwrap_or(Value::None))).borrow_objects();
pub static NEW_VARIABLE: Op = Op::function("_slim_lv1_unify_variable", "sympy_bela._runtime._slim_lv1_unify_variable", &[pos("arg", Ty::Any)], Ty::Any,
    |c, a| assemble(c, &VARIABLE, vec![("arg", a.value(0))])).borrow_objects();
pub static NEW_COMPOUND: Op = Op::function("_slim_lv1_unify_compound", "sympy_bela._runtime._slim_lv1_unify_compound", &[pos("op", Ty::Any), pos("args", Ty::Any)], Ty::Any,
    |c, a| assemble(c, &COMPOUND, vec![("op", a.value(0)), ("args", a.value(1))])).borrow_objects();
pub static NEW_CONDVARIABLE: Op = Op::function("_slim_lv1_unify_condvariable", "sympy_bela._runtime._slim_lv1_unify_condvariable", &[pos("arg", Ty::Any), pos("valid", Ty::Any)], Ty::Any,
    |c, a| assemble(c, &CONDVARIABLE, vec![("arg", a.value(0)), ("valid", a.value(1))])).borrow_objects();
crate::register_ops! { CORE_UNIFY, OCCURS, UNPACK, DECONSTRUCT, CONSTRUCT, REBUILD, UNIFY, ASSOCIATIVE, COMMUTATIVE, IS_ASSOCIATIVE, IS_COMMUTATIVE, NEW_VARIABLE, NEW_COMPOUND, NEW_CONDVARIABLE, REWRITES }
crate::register_classes! { COMPOUND, VARIABLE, CONDVARIABLE }
crate::register_shapes! { COMPOUND_SHAPE, VARIABLE_SHAPE, CONDVARIABLE_SHAPE }

/// Captured rule data. No frontend-owned mathematical state.
#[derive(Clone)]
pub struct Rule { source: Value, target: Value, variables: Value, condition: Option<Value>, assume: Option<Value> }
impl Rule {
    pub fn new(c: &Ctx<'_>, source: Value, target: Value, variables: Option<Value>, condition: Option<Value>, assume: Option<Value>) -> Result<Self> {
        let variables = match variables {
            Some(v) => match iter::of(c, &v) {
                Ok(it) => { let mut values = Vec::new(); while let Some(v) = c.host.next_item(&it)? { values.push(v); } Value::Tuple(values) },
                Err(_) => v,
            },
            None => Value::Tuple(vec![]),
        };
        let truthy = |v: Option<Value>| -> Result<Option<Value>> {
            match v { Some(v) if c.host.truthy(&v)? => Ok(Some(v)), _ => Ok(None) }
        };
        Ok(Self { source, target, variables, condition: truthy(condition)?, assume: truthy(assume)? })
    }
    pub fn apply(&self, c: &Ctx<'_>, expr: &Value, assumptions: Option<Value>) -> Value {
        let matches = unifier(c, &self.source, expr, None, Some(&self.variables));
        let rule = self.clone();
        let assumptions = assumptions.unwrap_or(Value::Bool(true));
        Value::iter(move || crate::iter_host::iter_ctx(|c| {
            while let Some(mapping) = c.host.next_item(&matches)? {
                let mapping = c.host.dictionary(match mapping { Value::Dict(items) => items, _ => unreachable!("unifier dictionary") })?;
                if let Some(condition) = &rule.condition {
                    let mut args = Vec::new();
                    let it = iter::of(c, &rule.variables)?;
                    while let Some(v) = c.host.next_item(&it)? {
                        args.push(c.host.call_method(&mapping, "get", vec![v.clone(), v], vec![])?);
                    }
                    let result = base::construct(c, condition, args, vec![])?;
                    if !c.host.truthy(&result)? { continue; }
                }
                if let Some(assume) = &rule.assume {
                    let prop = c.host.call_method(assume, "xreplace", vec![mapping.clone()], vec![])?;
                    let ask = base::global_value(c, "sympy", "ask", Value::None)
                        .map_err(|_| bela_core::Error::NotImplemented("bela has no ask (new-style assumptions)".into()))?;
                    if ask.is_none() { return Err(bela_core::Error::NotImplemented("bela has no ask (new-style assumptions)".into()).into()); }
                    let result = base::construct(c, &ask, vec![prop, assumptions.clone()], vec![])?;
                    if !c.host.truthy(&result)? { continue; }
                }
                let entries = c.host.call_method(&mapping, "items", vec![], vec![])?;
                let entries = iter::items(c, &entries)?.into_iter().map(|pair| {
                    let pair = iter::items(c, &pair)?; Ok((pair[0].clone(), pair[1].clone()))
                }).collect::<Result<Vec<_>>>()?;
                let result = if entries.is_empty() { rule.target.clone() } else { replace_top_down(c, &rule.target, &entries)? };
                let expr = base::global_value(c, "sympy.core", "Expr", Value::Class("Expr".into()))?;
                return Ok(Some(if c.host.instance_of(&result, &expr)? { rebuild(c, &result)? } else { result }));
            }
            Ok(None)
        }))
    }
}
/// Default strategies.subs traversal: the first changing replacement,
/// then its children, rebuilt with Basic.__new__ before expression rebuild.
fn replace_top_down(c: &Ctx<'_>, expr: &Value, entries: &[(Value, Value)]) -> Result<Value> {
    let mut result = expr.clone();
    for (key, value) in entries {
        let candidate = if compare::equal(c, expr, key)? { value.clone() } else { expr.clone() };
        if c.host.truthy(&compare::rich_not_equal(c, &candidate, expr)?)? { result = candidate; break; }
    }
    let basic = base::global_value(c, "sympy.core", "Basic", Value::Class("Basic".into()))?;
    if !c.host.instance_of(&result, &basic)? || c.host.truthy(&attr::get(c, &result, "is_Atom")?)? { return Ok(result); }
    let children = iter::items(c, &attr::get(c, &result, "args")?)?;
    let op = c.host.class_of(&result)?;
    let mut args = vec![op];
    for child in children { args.push(replace_top_down(c, &child, entries)?); }
    base::call_on_class(c, base::Base::Named("sympy.core", "Basic"), "__new__", args, vec![])
}
pub static REWRITES: Op = Op::function("_slim_lv1_rewrites", "sympy_bela._runtime._slim_lv1_rewrites", &[
    pos("source", Ty::Any), pos("target", Ty::Any), pos("expr", Ty::Any), opt("variables", Ty::Any, Lit::EmptyTuple),
    opt("condition", Ty::Any, Lit::None), opt("assume", Ty::Any, Lit::None), opt("assumptions", Ty::Any, Lit::Bool(true)),
], Ty::Any, |c, a| {
    let present = |v: Value| if v.is_none() { None } else { Some(v) };
    let rule = Rule::new(c, a.value(0), a.value(1), Some(a.value(3)), present(a.value(4)), present(a.value(5)))?;
    Ok(rule.apply(c, &a.value(2), Some(a.value(6))))
}).borrow_objects();

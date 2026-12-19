//! `sympy.assumptions.cnf.CNF` on the generic object model: a dict-layout
//! class whose state is a `set` of `frozenset`s of `Literal`s (`object::set`;
//! with a runtime these are Python's own sets, so iteration order is
//! CPython's). Each kernel follows SymPy's source call site by call site;
//! `CNF.to_CNF(prop)` is an explicit class call through the live binding
//! (`object::base`).
use crate::object::base;
use crate::object::class::ClassSpec;
use crate::object::{attr, set};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! {
    CNF_INIT, CNF_ADD, CNF_EXTEND, CNF_COPY, CNF_ADD_CLAUSES, CNF_FROM_PROP, CNF_IAND,
    CNF_ALL_PREDICATES, CNF_OR, CNF_AND,
}
crate::register_classes! { CNF, }

pub static CNF: ClassSpec = ClassSpec {
    key: "sympy.assumptions.cnf.CNF",
    name: "CNF",
    module: "sympy.assumptions.cnf",
    properties: &[],
    methods: &[
        &CNF_INIT,
        &super::cnf_conversion::CNF_TO_CNF,
        &super::cnf_conversion::CNF_CNF_TO_CNF,
        &CNF_ADD,
        &CNF_EXTEND,
        &CNF_COPY,
        &CNF_ADD_CLAUSES,
        &CNF_FROM_PROP,
        &CNF_IAND,
        &CNF_ALL_PREDICATES,
        &CNF_OR,
        &CNF_AND,
        &super::coverage_d1_cnf_fold::CNF_ALL_AND,
        &super::coverage_d1_cnf_fold::CNF_ALL_OR,
        &super::coverage_d2_cnf_apply::CNF_RCALL,
    ],
};

/// The items of `iter(v)`, drawn one at a time.
fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let it = crate::object::iter::of(c, v)?;
    let mut out = Vec::new();
    loop {
        let next = match &it {
            Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&it)?,
        };
        match next {
            Some(item) => out.push(item),
            None => return Ok(out),
        }
    }
}

/// `CNF(clauses)`: the module global `CNF`, called.
fn construct(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    let class = c
        .host
        .module_value(CNF.module, CNF.name, Value::ClassIdentity(CNF.identity()))?;
    c.host.call_kw(&class, args, vec![])
}

/// `a |= b` (`operator.ior`): `a.__ior__(b)` with its fallbacks; the
/// result, usually `a` itself, is what the source rebinds.
fn inplace_or(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(s) = set::of(a)
        && set::host(&s)?.is_none()
    {
        let r = attr::call(c, a, "__ior__", vec![b.clone()])?;
        if !matches!(r, Value::NotImplemented) {
            return Ok(r);
        }
    }
    let ior = c.host.module_value("operator", "ior", Value::None)?;
    c.host
        .call_method_preserving(&ior, "__call__", vec![a.clone(), b.clone()], vec![])
}

/// `set(iterable)` / `frozenset(iterable)`.
fn new_set(c: &Ctx<'_>, flavor: set::Flavor, iterable: Option<&Value>) -> Result<Value> {
    let s = match iterable {
        Some(v) => set::from_iterable(c, flavor, v)?,
        None => set::new(c, flavor)?,
    };
    Ok(Value::Shared(s.object()))
}

fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut clauses = a.value(1);
    // `if not clauses: clauses = set()`
    if !c.truthy(&clauses)? {
        clauses = new_set(c, set::Flavor::Set, None)?;
    }
    attr::set(c, &this, "clauses", clauses)?;
    Ok(Value::None)
}

fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = base::global_value(
        c,
        CNF.module,
        CNF.name,
        Value::ClassIdentity(CNF.identity()),
    )?;
    let cnf = attr::call(c, &class, "to_CNF", vec![a.value(1)])?;
    let clauses = attr::get(c, &cnf, "clauses")?;
    attr::call(c, &this, "add_clauses", vec![clauses])?;
    Ok(Value::None)
}

fn extend(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for p in items(c, &a.value(1))? {
        attr::call(c, &this, "add", vec![p])?;
    }
    Ok(this)
}

fn copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let clauses = attr::get(c, &a.value(0), "clauses")?;
    let copied = new_set(c, set::Flavor::Set, Some(&clauses))?;
    construct(c, vec![copied])
}

fn add_clauses(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    // `self.clauses |= clauses`
    let current = attr::get(c, &this, "clauses")?;
    let updated = inplace_or(c, &current, &a.value(1))?;
    attr::set(c, &this, "clauses", updated)?;
    Ok(Value::None)
}

fn from_prop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `res = cls(); res.add(prop); return res`
    let res = c.host.call_kw(&a.value(0), vec![], vec![])?;
    attr::call(c, &res, "add", vec![a.value(1)])?;
    Ok(res)
}

fn iand(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let clauses = attr::get(c, &a.value(1), "clauses")?;
    attr::call(c, &this, "add_clauses", vec![clauses])?;
    Ok(this)
}

fn all_predicates(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut predicates = new_set(c, set::Flavor::Set, None)?;
    for clause in items(c, &attr::get(c, &a.value(0), "clauses")?)? {
        // `predicates |= {arg.lit for arg in c}`
        let lits = items(c, &clause)?
            .iter()
            .map(|arg| attr::get(c, arg, "lit"))
            .collect::<Result<Vec<_>>>()?;
        let comprehension = Value::Shared(set::from_items(c, set::Flavor::Set, lits)?.object());
        predicates = inplace_or(c, &predicates, &comprehension)?;
    }
    Ok(predicates)
}

fn or(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let clauses = new_set(c, set::Flavor::Set, None)?;
    // `product(self.clauses, cnf.clauses)` takes both pools first.
    let left = items(c, &attr::get(c, &a.value(0), "clauses")?)?;
    let right = items(c, &attr::get(c, &a.value(1), "clauses")?)?;
    for x in &left {
        for y in &right {
            let tmp = new_set(c, set::Flavor::Set, Some(x))?;
            attr::call(c, &tmp, "update", vec![y.clone()])?;
            let frozen = new_set(c, set::Flavor::FrozenSet, Some(&tmp))?;
            attr::call(c, &clauses, "add", vec![frozen])?;
        }
    }
    construct(c, vec![clauses])
}

fn and(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mine = attr::get(c, &a.value(0), "clauses")?;
    let other = attr::get(c, &a.value(1), "clauses")?;
    let union = attr::call(c, &mine, "union", vec![other])?;
    construct(c, vec![union])
}

macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("CNF.", $name),
            concat!("sympy.assumptions.cnf.CNF.", $name),
            "CNF",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

method!(
    CNF_INIT,
    "__init__",
    &[pos("self", Ty::Any), opt("clauses", Ty::Any, Lit::None)],
    init
);
method!(
    CNF_ADD,
    "add",
    &[pos("self", Ty::Any), pos("prop", Ty::Any)],
    add
);
method!(
    CNF_EXTEND,
    "extend",
    &[pos("self", Ty::Any), pos("props", Ty::Any)],
    extend
);
method!(CNF_COPY, "copy", &[pos("self", Ty::Any)], copy);
method!(
    CNF_ADD_CLAUSES,
    "add_clauses",
    &[pos("self", Ty::Any), pos("clauses", Ty::Any)],
    add_clauses
);
pub static CNF_FROM_PROP: Op = Op::method(
    "CNF.from_prop",
    "sympy.assumptions.cnf.CNF.from_prop",
    "CNF",
    &[pos("cls", Ty::Any), pos("prop", Ty::Any)],
    Ty::Any,
    from_prop,
)
.borrow_objects()
.classmethod();
method!(
    CNF_IAND,
    "__iand__",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    iand
);
method!(
    CNF_ALL_PREDICATES,
    "all_predicates",
    &[pos("self", Ty::Any)],
    all_predicates
);
method!(
    CNF_OR,
    "_or",
    &[pos("self", Ty::Any), pos("cnf", Ty::Any)],
    or
);
method!(
    CNF_AND,
    "_and",
    &[pos("self", Ty::Any), pos("cnf", Ty::Any)],
    and
);

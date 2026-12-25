//! CB1 host-neutral implementation of the engine's group capabilities.
use crate::{Ctx, Result, Value};
use crate::object::{attr, base, iter, set, slot};
use crate::ops::combinatorics::{group, support as s};
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_combinatorics::{Error as CError, ErrorKind, Result as CResult};
use bela_combinatorics::homomorphisms::{Groups, Hom, Kind, OrderVal};
use bela_core::{Error, Special};

pub struct Services<'a, 'h> { pub c: &'a Ctx<'h>, error: Option<crate::NativeError> }
impl<'a, 'h> Services<'a, 'h> {
    pub fn new(c: &'a Ctx<'h>) -> Self { Self { c, error: None } }
    fn capture<T>(&mut self, value: Result<T>) -> CResult<T> {
        value.map_err(|e| { self.error.get_or_insert(e); CError::value("callback failed") })
    }
    pub fn fail(&mut self, error: CError) -> crate::NativeError {
        if let Some(error) = self.error.take() { return error; }
        if let Some(stop) = crate::rewriting::stopped_by(&error) { return stop.into(); }
        if let Some(message) = error.message.strip_prefix("RuntimeError: ") { return Error::Runtime(message.into()).into(); }
        match error.kind {
            ErrorKind::Type => Error::Type(error.message),
            ErrorKind::NotImplemented => Error::NotImplemented(error.message),
            _ => Error::InvalidArgument(error.message),
        }.into()
    }
}
fn module(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    c.host.module_value("sympy.combinatorics.fp_groups", name, Value::Builtin(name))
}
fn method(c: &Ctx<'_>, obj: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() && group::try_group(obj).is_some() {
        if name == "generate" { return method(c, obj, "generate_schreier_sims", args); }
        let name = format!("PermutationGroup.{name}");
        if let Some(op) = crate::find(&name) {
            let mut values = vec![obj.clone()]; values.extend(args);
            return op.run(c, &crate::bind::bind(op, values, Vec::<(&str, Value)>::new())?);
        }
    }
    attr::call(c, obj, name, args)
}
fn get(c: &Ctx<'_>, obj: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers() && let Some(st) = group::try_group(obj) {
        return Ok(match name {
            "identity" => s::perm(c, &st.borrow().g.identity())?,
            "generators" => s::perms(c, &st.borrow().g.gens)?,
            "strong_gens" => s::perms(c, &st.borrow_mut().g.strong_gens())?,
            "is_abelian" => Value::Bool(st.borrow_mut().g.is_abelian()),
            _ => return attr::get(c, obj, name),
        });
    }
    attr::get(c, obj, name)
}
fn order(c: &Ctx<'_>, value: &Value) -> Result<OrderVal> {
    let infinity = if c.host.exports_containers() {
        attr::get(c, &c.host.module_value("sympy.core", "S", Value::None)?, "Infinity")?
    } else { Value::Expr(c.core.special(Special::Infinity)) };
    if c.host.same_object(value, &infinity) { return Ok(OrderVal::Infinite); }
    if let Ok(integer) = t::bigint(c, value) { return Ok(OrderVal::int(integer)); }
    if c.host.instance_of(value, &classes::builtin(c, "float"))? {
        let ratio = s::items(c, &attr::call(c, value, "as_integer_ratio", vec![])?)?;
        return Ok(OrderVal::Finite(t::bigint(c, t::arg(&ratio, 0)?)?, t::bigint(c, t::arg(&ratio, 1)?)?));
    }
    let n = t::bigint(c, &attr::get(c, value, "p")?)?;
    let d = t::bigint(c, &attr::get(c, value, "q")?)?;
    Ok(OrderVal::Finite(n, d))
}
impl Groups for Services<'_, '_> {
    type G = Value;
    type E = Value;
    fn kind(&mut self, g: &Value) -> CResult<Kind> {
        let r = (|| {
            if classes::is_group(self.c, g)? { return Ok(Kind::Perm); }
            if attr::get(self.c, g, "is_FreeGroup").and_then(|v| self.c.truthy(&v)).unwrap_or(false) { return Ok(Kind::Free); }
            Ok(Kind::Fp)
        })(); self.capture(r)
    }
    fn identity(&mut self, g: &Value) -> CResult<Value> { let r = get(self.c, g, "identity"); self.capture(r) }
    fn mul(&mut self, a: &Value, b: &Value) -> CResult<Value> {
        let r = (|| {
            if self.c.host.exports_containers() {
                if let Some(value) = self.c.host.binary_object("*", a, b)? { return Ok(value); }
            }
            if let Some(value) = slot::binary(self.c, "*", a, b)? { return Ok(value); }
            if let (Some(p), Some(q)) = (s::try_af(self.c, a)?, s::try_af(self.c, b)?) {
                return s::perm_like(self.c, a, &bela_combinatorics::perm::mul(&p, &q));
            }
            Err(s::type_error(format!("unsupported operand type(s) for *: '{}' and '{}'", self.c.host.type_name(a), self.c.host.type_name(b))))
        })();
        self.capture(r)
    }
    fn pow(&mut self, a: &Value, n: i64) -> CResult<Value> {
        let r = (|| {
            if self.c.host.exports_containers() {
                if let Some(value) = self.c.host.binary_object("**", a, &Value::int(n))? { return Ok(value); }
            }
            if let Some(value) = slot::binary(self.c, "**", a, &Value::int(n))? { return Ok(value); }
            if let Some(p) = s::try_af(self.c, a)? { return s::perm_like(self.c, a, &bela_combinatorics::perm::pow(&p, n)); }
            Err(s::type_error("unsupported operand type(s) for **"))
        })();
        self.capture(r)
    }
    fn eq(&mut self, a: &Value, b: &Value) -> CResult<bool> { let r = self.c.host.eq(a, b); self.capture(r) }
    fn is_identity(&mut self, a: &Value) -> CResult<bool> {
        let r = (|| {
            if !self.c.host.exports_containers() && let Some(v) = s::try_af(self.c, a)? {
                return Ok(v.iter().enumerate().all(|(i, x)| i == *x));
            }
            get(self.c, a, "is_identity").and_then(|v| self.c.truthy(&v))
        })();
        self.capture(r)
    }
    fn contains(&mut self, g: &Value, a: &Value) -> CResult<bool> {
        let r = if !self.c.host.exports_containers() && group::try_group(g).is_some() {
            method(self.c, g, "contains", vec![a.clone()]).and_then(|v| self.c.truthy(&v))
        } else { slot::contains(self.c, g, a) }; self.capture(r)
    }
    fn order(&mut self, g: &Value) -> CResult<OrderVal> { let r = method(self.c, g, "order", vec![]).and_then(|v| order(self.c, &v)); self.capture(r) }
    fn generators(&mut self, g: &Value) -> CResult<Vec<Value>> { let r = get(self.c, g, "generators").and_then(|v| iter::items(self.c, &v)); self.capture(r) }
    fn elements(&mut self, g: &Value) -> CResult<Vec<Value>> { let r = method(self.c, g, "generate", vec![]).and_then(|v| iter::items(self.c, &v)); self.capture(r) }
    fn random(&mut self, g: &Value) -> CResult<Value> { let r = method(self.c, g, "random", vec![]); self.capture(r) }
    fn letters(&mut self, w: &Value) -> CResult<Vec<Value>> { let r = (|| (0..slot::len(self.c, w)?).map(|i| slot::get_item(self.c, w, &s::int(i))).collect())(); self.capture(r) }
    fn exponents(&mut self, w: &Value) -> CResult<Vec<i64>> {
        let r = (|| t::map_iter(self.c, &get(self.c, w, "array_form")?, |s| t::i64_(self.c, &slot::get_item(self.c, &s, &Value::int(1))?)))(); self.capture(r)
    }
    fn word(&mut self, w: &Value) -> CResult<bela_combinatorics::free_groups::Word> { let r = method(self.c, w, "_w", vec![]).and_then(|v| t::word(self.c, &v)); self.capture(r) }
    fn coset_limit(&mut self, _g: &Value) -> CResult<usize> {
        let r = (|| {
            let class = self.c.host.module_value("sympy.combinatorics.coset_table", "CosetTable", Value::Class("CosetTable".into()))?;
            t::usize_(self.c, &get(self.c, &class, "coset_table_max_limit")?)
        })(); self.capture(r)
    }
    fn dedup_set(&mut self, values: &[Value]) -> CResult<Vec<Value>> { let r = set::from_items(self.c, set::Flavor::Set, values.to_vec()).and_then(|s| set::items(self.c, &s)); self.capture(r) }
    fn perm_subgroup(&mut self, g: &Value, values: &[Value]) -> CResult<Value> { let r = method(self.c, g, "subgroup", vec![Value::List(values.to_vec())]); self.capture(r) }
    fn perm_group(&mut self, gens: &[Value]) -> CResult<Value> {
        let r = if self.c.host.exports_containers() { base::construct(self.c, &classes::group_class(), vec![Value::List(gens.to_vec())], vec![]) }
            else { gens.iter().map(|v| s::af(self.c, v)).collect::<Result<Vec<_>>>().and_then(|v| group::group_value(self.c, bela_combinatorics::group::series::group(v))) };
        self.capture(r)
    }
    fn fp_subgroup(&mut self, g: &Value, gens: &[Value], normal: bool) -> CResult<Value> {
        let r = module(self.c, "FpSubgroup").and_then(|class| base::construct(self.c, &class, vec![g.clone(), Value::List(gens.to_vec())], vec![("normal".into(), Value::Bool(normal))])); self.capture(r)
    }
    fn strong_gens(&mut self, g: &Value) -> CResult<Vec<Value>> { let r = get(self.c, g, "strong_gens").and_then(|v| iter::items(self.c, &v)); self.capture(r) }
    fn strong_gens_slp(&mut self, g: &Value, x: &Value) -> CResult<Vec<Value>> {
        let r = (|| {
            let state = group::group_ref(self.c, &classes::expression(self.c, g)?)?;
            let af = classes::af(self.c, x)?;
            let word = state.borrow().g.strong_gens_slp.get(&af).cloned().ok_or_else(|| crate::object::key_error(&Value::str("strong generator")))?;
            word.iter().map(|p| s::perm(self.c, p)).collect()
        })(); self.capture(r)
    }
    fn generator_product(&mut self, g: &Value, x: &Value, original: bool) -> CResult<Vec<Value>> { let r = method(self.c, g, "generator_product", vec![x.clone(), Value::Bool(original)]).and_then(|v| iter::items(self.c, &v)); self.capture(r) }
    fn reduce(&mut self, g: &Value, x: &Value) -> CResult<Value> { let r = method(self.c, g, "reduce", vec![x.clone()]); self.capture(r) }
    fn fp_equals(&mut self, g: &Value, a: &Value, b: &Value) -> CResult<Option<bool>> {
        let r = method(self.c, g, "equals", vec![a.clone(), b.clone()]).and_then(|v| if t::is_none(self.c, &v) { Ok(None) } else { self.c.truthy(&v).map(Some) }); self.capture(r)
    }
    fn make_confluent(&mut self, g: &Value) -> CResult<bool> { let r = method(self.c, g, "make_confluent", vec![]).and_then(|v| self.c.truthy(&v)); self.capture(r) }
    fn relators(&mut self, g: &Value) -> CResult<Vec<Vec<(usize, i64)>>> {
        let r = (|| {
            if !self.c.host.exports_containers()
                && crate::ops::combinatorics::group::try_group(g).is_some()
            {
                // The Python presentation facade only wraps this frozen
                // engine result as free words; native callers need the words.
                let state = group::group_ref(self.c, &classes::expression(self.c, g)?)?;
                let mut group = state.snapshot();
                let presentation = bela_combinatorics::fp_groups::presentation::presentation(&mut group)
                    .map_err(crate::rewriting::error)?;
                return Ok(presentation.map_or_else(Vec::new, |p| p.relators.into_iter()
                    .map(|word| word.0.into_iter().map(|(generator, power)| (generator as usize, power)).collect())
                    .collect()));
            }
            let pres = if attr::has(self.c, g, "relators")? { g.clone() }
                else if attr::has(self.c, g, "presentation")? { method(self.c, g, "presentation", vec![])? }
                else { self.c.call_value(&module(self.c, "_perm_presentation")?, vec![g.clone()])? };
            let syms = t::map_iter(self.c, &get(self.c, &pres, "generators")?, |x| slot::get_item(self.c, &get(self.c, &x, "ext_rep")?, &Value::int(0)))?;
            t::map_iter(self.c, &get(self.c, &pres, "relators")?, |rel| {
                t::map_iter(self.c, &get(self.c, &rel, "array_form")?, |syl| {
                    let sym = slot::get_item(self.c, &syl, &Value::int(0))?;
                    let p = t::i64_(self.c, &slot::get_item(self.c, &syl, &Value::int(1))?)?;
                    let mut idx = None;
                    for (i, s) in syms.iter().enumerate() { if self.c.host.eq(s, &sym)? { idx = Some(i); break; } }
                    Ok((idx.ok_or_else(|| crate::object::key_error(&Value::str("symbol")))?, p))
                })
            })
        })(); self.capture(r)
    }
    fn is_subgroup(&mut self, h: &Value, g: &Value) -> CResult<bool> { let r = method(self.c, h, "is_subgroup", vec![g.clone()]).and_then(|v| self.c.truthy(&v)); self.capture(r) }
    fn is_abelian(&mut self, g: &Value) -> CResult<bool> { let r = get(self.c, g, "is_abelian").and_then(|v| self.c.truthy(&v)); self.capture(r) }
    fn simplify(&mut self, g: &Value) -> CResult<Value> { let r = module(self.c, "simplify_presentation").and_then(|f| self.c.call_value(&f, vec![g.clone()])); self.capture(r) }
    fn to_perm_group(&mut self, g: &Value) -> CResult<(Value, Hom<Value, Value>)> {
        let r = (|| {
            let tuple = method(self.c, g, "_to_perm_group", vec![])?;
            let p = slot::get_item(self.c, &tuple, &Value::int(0))?;
            let h = get(self.c, &slot::get_item(self.c, &tuple, &Value::int(1))?, "_st")?;
            let h = super::slim_cb1_hom::handle(self.c, &h)?;
            let hom = h.lock().map_err(crate::object::poisoned)?.clone();
            Ok((p, hom))
        })(); self.capture(r)
    }
}

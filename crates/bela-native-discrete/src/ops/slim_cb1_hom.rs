//! CB1 homomorphism records and operations; Python only views this payload.
use crate::{Ctx, Result, Value, shared::Shared};
use crate::object::{iter, poisoned};
use crate::op::{Op, Ty, pos, varargs};
use crate::ops::combinatorics::support as s;
use super::{slim_cb1_hom_groups::Services, slim_cb1_support as t};
use bela_combinatorics::homomorphisms::{self as hm, Hom, isomorphism};
use bela_core::Error;

pub type State = Hom<Value, Value>;
pub type Handle = Shared<State>;
static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols { name: "slim_cb1_hom", ..crate::protocols::Protocols::EMPTY };
fn wrap(hom: State) -> Value { Value::Shared(Shared::with_protocols("_HomState", &PROTOCOLS, hom).object()) }
pub fn handle(c: &Ctx<'_>, value: &Value) -> Result<Handle> {
    let object = match value { Value::Shared(object) => Some(object.clone()), _ => c.host.shared_object(value)? };
    object.and_then(|v| v.typed::<State>()).ok_or_else(|| s::type_error("expected homomorphism state"))
}
fn pairs(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    t::map_iter(c, value, |pair| {
        let p = s::items(c, &pair)?;
        if p.len() != 2 { return Err(s::type_error(format!("expected tuple of length 2, but got tuple of length {}", p.len()))); }
        Ok((p[0].clone(), p[1].clone()))
    })
}
fn commit(state: &Handle, value: State) -> Result<()> {
    // The displaced payload can release foreign objects/finalizers.
    let old = { let mut guard = state.lock().map_err(poisoned)?; std::mem::replace(&mut *guard, value) };
    drop(old);
    Ok(())
}
fn run(c: &Ctx<'_>, state: Handle, name: &str, args: &[Value]) -> Result<Value> {
    let mut h = state.lock().map_err(poisoned)?.clone();
    let mut services = Services::new(c);
    let a = |i| t::arg(args, i);
    macro_rules! r { ($e:expr) => { $e.map_err(|e| services.fail(e))? }; }
    let result = (|| -> Result<Value> {
    let out = match name {
        "domain" => h.domain.clone(), "codomain" => h.codomain.clone(),
        "images" => Value::List(h.images.iter().map(|(k, v)| Value::Tuple(vec![k.clone(), v.clone()])).collect()),
        "_kernel" => h.kernel.clone().unwrap_or(Value::None), "_image" => h.image.clone().unwrap_or(Value::None),
        "set_kernel" => { let k = a(0)?; h.kernel = if t::is_none(c, k) { None } else { Some(k.clone()) }; Value::None }
        "set_image" => { let k = a(0)?; h.image = if t::is_none(c, k) { None } else { Some(k.clone()) }; Value::None }
        "invert" => r!(hm::invert(&mut services, &mut h, a(0)?)),
        "apply" => r!(hm::apply(&mut services, &h, a(0)?)),
        "kernel" => r!(hm::kernel(&mut services, &mut h)),
        "image" => r!(hm::image(&mut services, &mut h)),
        "is_injective" => Value::Bool(r!(hm::is_injective(&mut services, &mut h))),
        "is_surjective" => r!(hm::is_surjective(&mut services, &mut h)).map_or(Value::None, Value::Bool),
        "is_isomorphism" => Value::Bool(r!(hm::is_isomorphism(&mut services, &mut h))),
        "is_trivial" => Value::Bool(r!(hm::is_trivial(&mut services, &mut h))),
        "compose" => {
            let other = handle(c, a(0)?)?;
            let mut o = other.lock().map_err(poisoned)?.clone();
            let result = hm::compose(&mut services, &h, &mut o).map_err(|e| services.fail(e));
            commit(&other, o)?;
            wrap(result?)
        }
        "restrict_to" => wrap(r!(hm::restrict_to(&mut services, &h, a(0)?))),
        "invert_subgroup" => r!(hm::invert_subgroup(&mut services, &mut h, a(0)?)),
        _ => return Err(Error::NotImplemented(format!("GroupHomomorphism.{name}")).into()),
    };
    Ok(out)
    })();
    commit(&state, h)?;
    result
}
pub static NEW: Op = Op::function(
    "hom_new", "sympy_bela.ext._slim_cb1.hom_new", &[pos("domain", Ty::Any), pos("codomain", Ty::Any), pos("images", Ty::Any)], Ty::Any,
    |c, a| Ok(wrap(Hom::new(a.value(0), a.value(1), pairs(c, &a.value(2))?))),
).borrow_objects();
pub static CONSTRUCT: Op = Op::function(
    "hom_homomorphism", "sympy_bela.ext._slim_cb1.hom_homomorphism", &[pos("domain", Ty::Any), pos("codomain", Ty::Any), pos("gens", Ty::Any), pos("images", Ty::Any), pos("check", Ty::Truthy)], Ty::Any,
    |c, a| {
        let check = t::bool_(c, &a.value(4))?;
        let mut services = Services::new(c);
        let gens = iter::items(c, &a.value(2))?;
        let images = iter::items(c, &a.value(3))?;
        hm::homomorphism(&mut services, &a.value(0), &a.value(1), &gens, &images, check).map(wrap).map_err(|e| services.fail(e))
    },
).borrow_objects();
pub static CHECK: Op = Op::function(
    "hom_check", "sympy_bela.ext._slim_cb1.hom_check", &[pos("domain", Ty::Any), pos("codomain", Ty::Any), pos("images", Ty::Any)], Ty::Any,
    |c, a| {
        let mut services = Services::new(c);
        let pairs = pairs(c, &a.value(2))?;
        hm::check_homomorphism(&mut services, &a.value(0), &a.value(1), &pairs).map(Value::Bool).map_err(|e| services.fail(e))
    },
).borrow_objects();
pub static ISOMORPHISM: Op = Op::function(
    "hom_isomorphism", "sympy_bela.ext._slim_cb1.hom_isomorphism", &[pos("g", Ty::Any), pos("h", Ty::Any), pos("isomorphism", Ty::Truthy)], Ty::Any,
    |c, a| {
        let flag = t::bool_(c, &a.value(2))?;
        let mut services = Services::new(c);
        let (found, hom) = isomorphism::group_isomorphism(&mut services, &a.value(0), &a.value(1), flag).map_err(|e| services.fail(e))?;
        Ok(Value::Tuple(vec![Value::Bool(found), hom.map_or(Value::None, wrap)]))
    },
).borrow_objects();
pub static HOM: Op = Op::function(
    "hom", "sympy_bela.ext._slim_cb1.hom", &[pos("st", Ty::Any), pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| run(c, handle(c, &a.value(0))?, &c.string(&a.value(1), "op")?, &a.varargs),
).borrow_objects();
crate::register_ops! { NEW, CONSTRUCT, CHECK, ISOMORPHISM, HOM, }

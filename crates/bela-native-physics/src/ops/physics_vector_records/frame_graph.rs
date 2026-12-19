//! Frame relation search and reciprocal direction-cosine caches.
use super::check_frame;
use super::kinematics::{SourceKin, call, item, same};
use crate::object::{attr, base, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;
use bela_physics::vector::{Relation, kinematics};

fn dict_class(c: &Ctx<'_>) -> Result<Value> {
    c.host.class_of(&Value::Dict(vec![]))
}
fn dict_method(c: &Ctx<'_>, dictionary: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let class = dict_class(c)?;
        let method = attr::get(c, &class, name)?;
        let args = std::iter::once(dictionary.clone()).chain(args).collect();
        base::construct(c, &method, args, vec![])
    } else {
        base::call_on_class(
            c,
            base::Base::Named("builtins", "dict"),
            name,
            std::iter::once(dictionary.clone()).chain(args).collect(),
            vec![],
        )
    }
}

pub static PATH: Op = Op::method(
    "ReferenceFrame._dict_list",
    "sympy.physics.vector.frame.ReferenceFrame._dict_list",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("num", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let mut relation = None;
        for (i, r) in [Relation::Orientation, Relation::AngVel, Relation::AngAcc]
            .into_iter()
            .enumerate()
        {
            if c.truthy(
                &c.host
                    .rich_compare("==", &a.value(2), &Value::int(i as i64))?,
            )? {
                relation = Some(r);
                break;
            }
        }
        let relation = relation
            .ok_or_else(|| Error::InvalidArgument("Valid values for num are 0, 1, or 2.".into()))?;
        let path =
            kinematics::frame_path(&mut SourceKin { c }, &a.value(0), &a.value(1), relation)?;
        Ok(Value::Shared(list::new(path).object()))
    },
)
.source_frame();

pub static DCM: Op = Op::method(
    "ReferenceFrame.dcm",
    "sympy.physics.vector.frame.ReferenceFrame.dcm",
    "ReferenceFrame",
    &[pos("self", Ty::Any), pos("otherframe", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let other = a.value(1);
        check_frame(c, &other)?;
        let cache = attr::get(c, &this, "_dcm_cache")?;
        let class = dict_class(c)?;
        if !c.host.subclass_of(&c.host.class_of(&cache)?, &class)? {
            return Err(Error::Type(format!(
                "'{}' object cannot be cast as 'dict'",
                c.host.type_name(&cache)
            ))
            .into());
        }
        let sentinel = if c.host.exports_containers() {
            c.host.list_value(&Value::List(vec![]))?
        } else {
            Value::Shared(list::new(vec![]).object())
        };
        let cached = dict_method(c, &cache, "get", vec![other.clone(), sentinel.clone()])?;
        if !same(c, &cached, &sentinel) {
            return Ok(cached);
        }
        let path = attr::call(c, &this, "_dict_list", vec![other.clone(), Value::int(0)])?;
        let mut output = call(c, "eye", vec![Value::int(3)])?;
        let length = c.host.len_object(&path)?;
        for i in 0..(length - 1) {
            let left = item(c, &path, i)?;
            let right = item(c, &path, i + 1)?;
            let step = slot::get_item(c, &attr::get(c, &left, "_dcm_dict")?, &right)?;
            output = super::vector_arithmetic::multiply_matrices(c, &output, &step)?;
        }
        dict_method(
            c,
            &cache,
            "__setitem__",
            vec![other.clone(), output.clone()],
        )?;
        slot::set_item(
            c,
            &attr::get(c, &other, "_dcm_cache")?,
            this,
            attr::get(c, &output, "T")?,
        )?;
        Ok(output)
    },
)
.source_frame();

crate::register_ops! { PATH, DCM, }

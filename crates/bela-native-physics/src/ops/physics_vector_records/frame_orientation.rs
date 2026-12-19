//! Live direction-cosine graph publication and fixed-axis orientation.
use super::{
    check_frame, check_vector,
    kinematics::{SourceKin, item},
};
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};
use std::collections::VecDeque;
use bela_core::Error;
use bela_physics::vector::{kinematics, rotation_order};

pub static STORE_DCM:Op=Op::method("ReferenceFrame._dcm","sympy.physics.vector.frame.ReferenceFrame._dcm","ReferenceFrame",&[
    pos("self",Ty::Any),pos("parent",Ty::Any),pos("parent_orient",Ty::Any)
],Ty::Any,|c,a|{
    let this=a.value(0);let parent=a.value(1);let orientation=a.value(2);
    let cache=attr::get(c,&this,"_dcm_cache")?;
    let frames=iter::items(c,&attr::call(c,&cache,"keys",vec![])?)?;
    if slot::contains(c,&cache,&parent)? {
        let adjacent=attr::get(c,&this,"_dcm_dict")?;
        for frame in &frames {if slot::contains(c,&adjacent,frame)? {slot::del_item(c,&attr::get(c,frame,"_dcm_dict")?,&this)?;}}
        for frame in frames {slot::del_item(c,&attr::get(c,&frame,"_dcm_cache")?,&this)?;}
        let dictionary=Value::Shared(dict::new(dict::Flavor::Dict).object());
        attr::set(c,&this,"_dcm_dict",dictionary.clone())?;
        slot::set_item(c,&attr::get(c,&this,"_dlist")?,Value::int(0),dictionary)?;
        attr::set(c,&this,"_dcm_cache",Value::Shared(dict::new(dict::Flavor::Dict).object()))?;
    } else {
        let mut visited=Vec::new();let mut queue=VecDeque::from(frames);let mut done=false;
        while let Some(node)=queue.pop_front() {
            let mut seen=false;
            for visited in &visited {if c.host.eq(visited,&node)? {seen=true;break;}}
            if seen {continue;}
            visited.push(node.clone());
            let cursor=iter::of(c,&attr::call(c,&attr::get(c,&node,"_dcm_dict")?,"keys",vec![])?)?;
            while let Some(neighbor)=c.host.next_object(&cursor)? {
                if c.host.eq(&neighbor,&parent)? {
                    let warn=c.host.module_value("warnings","warn",Value::None)?;
                    if !matches!(warn,Value::None) {base::construct(c,&warn,vec![Value::str("Loops are defined among the orientation of frames. This is likely not desired and may cause errors in your calculations.")],vec![])?;}
                    done=true;break;
                }
                queue.push_back(neighbor);
            }
            if done {break;}
        }
    }
    let transpose=attr::get(c,&orientation,"T")?;
    slot::set_item(c,&attr::get(c,&this,"_dcm_dict")?,parent.clone(),transpose.clone())?;
    slot::set_item(c,&attr::get(c,&parent,"_dcm_dict")?,this.clone(),orientation.clone())?;
    slot::set_item(c,&attr::get(c,&this,"_dcm_cache")?,parent.clone(),transpose)?;
    slot::set_item(c,&attr::get(c,&parent,"_dcm_cache")?,this,orientation)?;
    Ok(Value::None)
}).source_frame();

pub static AXIS: Op = Op::method(
    "ReferenceFrame.orient_axis",
    "sympy.physics.vector.frame.ReferenceFrame.orient_axis",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("parent", Ty::Any),
        pos("axis", Ty::Any),
        pos("angle", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let parent = a.value(1);
        check_frame(c, &parent)?;
        let class = base::global_value(
            c,
            "sympy.physics.vector",
            "Vector",
            Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
        )?;
        let (axis, angle) = (a.value(2), a.value(3));
        let (axis, angle) =
            if !c.host.instance_of(&axis, &class)? && c.host.instance_of(&angle, &class)? {
                (angle, axis)
            } else {
                (axis, angle)
            };
        check_vector(c, &axis)?;
        let angle = c.sympify_expr(&angle)?;
        kinematics::orient_axis(&mut SourceKin { c }, &this, &parent, &axis, &angle)?;
        Ok(Value::None)
    },
)
.source_frame();

pub fn order_axes(order: &str, message: &str) -> Result<Vec<usize>> {
    rotation_order(order).ok_or_else(|| Error::Type(message.into()).into())
}

fn orient(
    c: &Ctx<'_>,
    this: &Value,
    parent: &Value,
    rot_type: &Value,
    amounts: &Value,
    order: &Value,
) -> Result<Value> {
    check_frame(c, parent)?;
    let text = c.host.to_str(order)?;
    let kind = c.host.uppercase_object(rot_type)?;
    let order = order_axes(&text, "The supplied order is not an approved type")?
        .iter()
        .map(usize::to_string)
        .collect::<String>();
    if c.host.eq(&kind, &Value::str("AXIS"))? {
        attr::call(
            c,
            this,
            "orient_axis",
            vec![parent.clone(), item(c, amounts, 1)?, item(c, amounts, 0)?],
        )?;
    } else if c.host.eq(&kind, &Value::str("DCM"))? {
        attr::call(
            c,
            this,
            "orient_explicit",
            vec![parent.clone(), amounts.clone()],
        )?;
    } else if c.host.eq(&kind, &Value::str("BODY"))? {
        attr::call(
            c,
            this,
            "orient_body_fixed",
            vec![parent.clone(), amounts.clone(), Value::str(&order)],
        )?;
    } else if c.host.eq(&kind, &Value::str("SPACE"))? {
        attr::call(
            c,
            this,
            "orient_space_fixed",
            vec![parent.clone(), amounts.clone(), Value::str(&order)],
        )?;
    } else if c.host.eq(&kind, &Value::str("QUATERNION"))? {
        attr::call(
            c,
            this,
            "orient_quaternion",
            vec![parent.clone(), amounts.clone()],
        )?;
    } else {
        return Err(Error::Unsupported("That is not an implemented rotation".into()).into());
    }
    Ok(Value::None)
}

pub static ORIENT: Op = Op::method(
    "ReferenceFrame.orient",
    "sympy.physics.vector.frame.ReferenceFrame.orient",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("parent", Ty::Any),
        pos("rot_type", Ty::Any),
        pos("amounts", Ty::Any),
        opt("rot_order", Ty::Any, Lit::Str("")),
    ],
    Ty::Any,
    |c, a| {
        orient(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
        )
    },
)
.source_frame();

pub static ORIENT_NEW: Op = Op::method(
    "ReferenceFrame.orientnew",
    "sympy.physics.vector.frame.ReferenceFrame.orientnew",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("newname", Ty::Any),
        pos("rot_type", Ty::Any),
        pos("amounts", Ty::Any),
        opt("rot_order", Ty::Any, Lit::Str("")),
        opt("variables", Ty::Any, Lit::None),
        opt("indices", Ty::Any, Lit::None),
        opt("latexs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let class = c.host.class_of(&this)?;
        let new = base::construct(
            c,
            &class,
            vec![a.value(1)],
            vec![
                ("variables".into(), a.value(5)),
                ("indices".into(), a.value(6)),
                ("latexs".into(), a.value(7)),
            ],
        )?;
        orient(c, &new, &this, &a.value(2), &a.value(3), &a.value(4))?;
        Ok(new)
    },
)
.source_frame();

crate::register_ops! { STORE_DCM,AXIS,ORIENT,ORIENT_NEW, }

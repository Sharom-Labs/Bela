//! Source Kane capabilities over canonical frame/point/body owners.
use super::*;
use crate::ops::physics_vector_records::kinematics::SourceKin;
use bela_core::Expr;
use bela_physics::mechanics::{BodyParts, Kane, KaneState};
fn instance(c: &Ctx<'_>, b: &Value, name: &str) -> Result<bool> {
    let spec = match name {
        "RigidBody" => &crate::ops::slim_ph5_rigid::CLASS,
        "Particle" => &crate::ops::slim_ph5_body::PARTICLE,
        _ => unreachable!(),
    };
    let cls = base::global_value(
        c,
        "sympy.physics.mechanics",
        name,
        Value::ClassIdentity(spec.identity()),
    )?;
    c.host.instance_of(b, &cls)
}
fn msubs_obj(c: &Ctx<'_>, value: &Value, map: &[(Expr, Expr)]) -> Result<Value> {
    let dict = new_dict(c)?;
    for (k, v) in map {
        slot::set_item(c, &dict, Value::Expr(k.clone()), Value::Expr(v.clone()))?;
    }
    function(c, "msubs", vec![value.clone(), dict])
}
impl Kane for SourceKin<'_, '_> {
    type Dyadic = Value;
    type Body = Value;
    type Loads = Value;
    fn body(&mut self, b: &Value) -> Result<BodyParts<Self>> {
        if instance(self.c, b, "RigidBody")? {
            return Ok(BodyParts::Rigid {
                mass: self.c.convert(&attr::get(self.c, b, "mass")?)?,
                inertia: attr::get(self.c, b, "central_inertia")?,
                masscenter: attr::get(self.c, b, "masscenter")?,
                frame: attr::get(self.c, b, "frame")?,
            });
        }
        if instance(self.c, b, "Particle")? {
            return Ok(BodyParts::Particle {
                mass: self.c.convert(&attr::get(self.c, b, "mass")?)?,
                point: attr::get(self.c, b, "point")?,
            });
        }
        Err(Error::Type(
            "The body list may only contain either RigidBody or Particle as list elements.".into(),
        )
        .into())
    }
    fn parse_loads(&mut self, loads: &Value, frame: &Value) -> Result<(Vec<Value>, Vec<Value>)> {
        let parsed = function(self.c, "_f_list_parser", vec![loads.clone(), frame.clone()])?;
        Ok((
            crate::context::readers::list(self.c, &item(self.c, &parsed, 0)?)?,
            crate::context::readers::list(self.c, &item(self.c, &parsed, 1)?)?,
        ))
    }
    fn s_msubs(&mut self, e: &Expr, map: &[(Expr, Expr)]) -> Result<Expr> {
        self.c
            .convert(&msubs_obj(self.c, &Value::Expr(e.clone()), map)?)
    }
    fn v_msubs(&mut self, v: &Value, map: &[(Expr, Expr)]) -> Result<Value> {
        msubs_obj(self.c, v, map)
    }
    fn d_msubs(&mut self, d: &Value, map: &[(Expr, Expr)]) -> Result<Value> {
        msubs_obj(self.c, d, map)
    }
    fn v_dot(&mut self, a: &Value, b: &Value) -> Result<Expr> {
        self.c
            .convert(&attr::call(self.c, a, "dot", vec![b.clone()])?)
    }
    fn d_dot(&mut self, d: &Value, v: &Value) -> Result<Value> {
        attr::call(self.c, d, "dot", vec![v.clone()])
    }
    fn d_dt(&mut self, d: &Value, f: &Value) -> Result<Value> {
        attr::call(self.c, d, "dt", vec![f.clone()])
    }
    fn check_frame(&mut self, f: &Value) -> Result<()> {
        crate::ops::physics_vector_records::check_frame(self.c, f)
    }
}
pub(super) struct State {
    u: Vec<Expr>,
    udot: Vec<Expr>,
    uaux: Vec<Expr>,
    map: Option<Vec<(Expr, Expr)>>,
    dep: Option<(usize, Matrix)>,
}
impl State {
    pub(super) fn of(c: &Ctx<'_>, this: &Value) -> Result<Self> {
        let map = attr::get(c, this, "_qdot_u_map")?;
        let map = if none(c, &map) {
            None
        } else {
            let it = c.host.iterator(&attr::call(c, &map, "items", vec![])?)?;
            let mut pairs = vec![];
            while let Some(pair) = c.host.next_object(&it)? {
                let (k, v) = crate::ops::slim_ph6_util::pair(c, &pair)?;
                pairs.push((c.convert(&k)?, c.convert(&v)?));
            }
            Some(pairs)
        };
        let udep = attr::get(c, this, "_udep")?;
        let dep = if c.truthy(&udep)? {
            Some((
                slot::len(c, &udep)?,
                engine_matrix(c, &attr::get(c, this, "_Ars")?)?,
            ))
        } else {
            None
        };
        Ok(Self {
            u: exprs(c, &attr::get(c, this, "u")?)?,
            udot: exprs(c, &attr::get(c, this, "_udot")?)?,
            uaux: exprs(c, &attr::get(c, this, "_uaux")?)?,
            map,
            dep,
        })
    }
    pub(super) fn view(&self) -> KaneState<'_> {
        KaneState {
            u: &self.u,
            udot: &self.udot,
            uaux: &self.uaux,
            qdot_u_map: self.map.as_deref(),
            dependent: self.dep.as_ref().map(|(n, m)| (*n, m)),
        }
    }
}

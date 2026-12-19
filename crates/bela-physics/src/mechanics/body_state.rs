//! Body constructor field order over a caller's canonical live store.
//! No cached fields: setters and allocation may run user code or fail.
pub trait Store {
    type Value: Clone;
    type Error;
    fn set(&mut self, field: &'static str, value: Self::Value) -> Result<(), Self::Error>;
    fn default_mass(&mut self, name: &Self::Value) -> Result<Self::Value, Self::Error>;
    fn default_center(&mut self, name: &Self::Value) -> Result<Self::Value, Self::Error>;
    fn zero(&mut self) -> Self::Value;
    fn points(&mut self) -> Self::Value;
}

/// The name has already passed the runtime string check. Defaults are
/// allocated mass-before-center and public setters remain virtual.
pub fn initialize<S: Store>(
    store: &mut S,
    name: S::Value,
    center: Option<S::Value>,
    mass: Option<S::Value>,
) -> Result<(), S::Error> {
    store.set("_name", name.clone())?;
    let mass = match mass {
        Some(value) => value,
        None => store.default_mass(&name)?,
    };
    let center = match center {
        Some(value) => value,
        None => store.default_center(&name)?,
    };
    store.set("mass", mass)?;
    store.set("masscenter", center)?;
    let zero = store.zero();
    store.set("potential_energy", zero)?;
    let points = store.points();
    store.set("points", points)
}

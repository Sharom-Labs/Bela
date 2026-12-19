//! Point record initialization, independent of the runtime and container store.

/// Storage operations for the canonical Point record. Container handles are
/// cloned, not their contents: `_pdlist` must alias the three dictionaries.
pub trait Store {
    type Value: Clone;
    type Error;

    fn dictionary(&mut self) -> Result<Self::Value, Self::Error>;
    fn list(&mut self, values: Vec<Self::Value>) -> Result<Self::Value, Self::Error>;
    fn set(&mut self, name: &'static str, value: Self::Value) -> Result<(), Self::Error>;
}

pub const RELATIONS: [&str; 3] = ["_pos_dict", "_vel_dict", "_acc_dict"];

/// Assign fields in source order, including observable partial initialization
/// when a subclass setter raises. Do not hold a record lock across `set`.
pub fn initialize<S: Store>(store: &mut S, name: S::Value) -> Result<(), S::Error> {
    store.set("name", name)?;
    let mut dictionaries = Vec::new();
    for field in RELATIONS {
        let dictionary = store.dictionary()?;
        store.set(field, dictionary.clone())?;
        dictionaries.push(dictionary);
    }
    let relations = store.list(dictionaries)?;
    store.set("_pdlist", relations)
}

//! Generator hashes must match the ordinary source set/tuple hash composition.
use bela_native::{
    Value,
    object::set::{Key, Table},
};
use bela_native_polys::ops::slim_po3_assembly::generator_plan;

#[test]
fn generator_hashes_match_shared_tables() {
    for n in 0..9 {
        for coefficient in [i64::MIN, -2, 0, 1, 104729, i64::MAX] {
            for parent in [i64::MIN, -2, 0, 1, i64::MAX] {
                let (keys, hashes) = generator_plan(n, coefficient, parent).unwrap();
                assert_eq!(keys.len(), n);
                for (index, (key, actual)) in keys.into_iter().zip(hashes).enumerate() {
                    let key = key.unwrap();
                    assert_eq!(key.len(), n);
                    assert_eq!(key.iter().sum::<i64>(), 1);
                    assert_eq!(key[index], 1);
                    let monomial = bela_core::python_hash::tuple_hash_values(key);
                    let term = bela_core::python_hash::tuple_hash_values([monomial, coefficient]);
                    let mut table = Table::new();
                    table.add(Key(Value::None), term as u64);
                    let expected = bela_core::python_hash::tuple_hash_values([
                        parent,
                        table.frozenset_hash() as i64,
                    ]);
                    assert_eq!(actual, expected);
                }
            }
        }
    }
}

#[test]
fn fixed_integer_bases_match_uncached_generator_plans() {
    use bela_native_polys::ops::slim_po3_assembly::integer_generator_plan;
    for n in 0..33 {
        for parent in [i64::MIN, -2, -1, 0, 1, 104729, i64::MAX] {
            let expected = generator_plan(n, 1, parent);
            let actual = integer_generator_plan(n, parent);
            match (actual, expected) {
                (Some((keys, hashes)), Some((expected_keys, expected_hashes))) => {
                    assert_eq!(keys.as_ref(), expected_keys.as_slice());
                    assert_eq!(hashes, expected_hashes);
                }
                (None, None) => {}
                _ => panic!("integer basis plan differs for {n}, {parent}"),
            }
        }
    }
}

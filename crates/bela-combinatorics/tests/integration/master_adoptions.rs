//! Correctness adoptions from SymPy master 33ba4758383a77c8a49a97f01ba08d7184fb59db.
use bela_combinatorics::coset_table::CosetTable;
use bela_combinatorics::free_groups::Word;
use bela_combinatorics::group::{PermGroup, named};
use bela_combinatorics::perm::{self, cycle::Cycle};

#[test]
fn identity_only_generators_keep_their_action_degree() {
    for degree in [0, 1, 2, 4, 7] {
        for dups in [false, true] {
            for copies in [2, 3] {
                let identity = perm::identity(degree);
                let normalized =
                    PermGroup::normalize_gens(vec![identity.clone(); copies], dups, None);
                assert_eq!(normalized, vec![identity.clone()]);
                let mut group = PermGroup::from_gens(normalized);
                assert_eq!(group.degree, degree);
                assert_eq!(group.identity(), identity);
                assert!(group.is_trivial());
                assert_eq!(group.order(), 1.into());
            }
        }
    }
    for dups in [false, true] {
        let normalized =
            PermGroup::normalize_gens(vec![perm::identity(3), perm::identity(6)], dups, None);
        assert_eq!(normalized, vec![perm::identity(6)]);
    }
}

#[test]
fn identity_elimination_is_an_error() {
    let x = Word::generator(0);
    for w in [Word::identity(), x.clone(), x.pow(5)] {
        for all in [false, true] {
            for inverse in [false, true] {
                let err = w
                    .eliminate_word(&Word::identity(), Some(&x), all, inverse)
                    .unwrap_err();
                assert_eq!(err.message, "gen must be a non-empty word");
                assert!(
                    w.eliminate_words(&[(Word::identity(), None)], all, inverse)
                        .is_err()
                );
            }
        }
    }
}

#[test]
fn cyclic_words_reduce_and_identity_is_its_own_conjugate() {
    let x = Word::generator(0);
    let y = Word::generator(1);
    let w = x.mul(&y).mul(&x.inverse());
    assert_eq!(w.cyclic_subword(1, 4).unwrap(), y);
    let id = Word::identity();
    assert_eq!(id.cyclic_subword(3, 7).unwrap(), id);
    assert_eq!(id.cyclic_conjugates(), vec![id.clone()]);
    assert!(id.is_cyclic_conjugate(&id));
    assert!(!x.is_cyclic_conjugate(&id));

    let mut seed = 0x29033u64;
    for _ in 0..256 {
        let mut w = Word::identity();
        let mut letters = Vec::new();
        for _ in 0..24 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let l = ((seed >> 32) % 6) as i32;
            let l = if l < 3 { l + 1 } else { -(l - 2) };
            letters.push(l);
            w = w.mul(&Word::from_letter(l));
        }
        assert_eq!(Word::from_letters(&letters), w);
        assert!(w.mul(&w.inverse()).is_identity());
        let ls = w.letters();
        for start in 0..ls.len() {
            let expected = w
                .subword(start as i64, ls.len() as i64, true)
                .unwrap()
                .mul(&w.subword(0, start as i64, true).unwrap());
            assert_eq!(
                w.cyclic_subword(start as i64, (start + ls.len()) as i64)
                    .unwrap(),
                expected
            );
        }
    }
}

#[test]
fn small_named_groups_and_cached_normality() {
    let mut a = named::alternating_group(2);
    assert_eq!(a.degree, 2);
    assert_eq!(a.gens, vec![vec![0, 1]]);
    assert_eq!(a.order(), 1.into());
    assert!(!a.is_transitive(true));
    let mut trivial = named::abelian_group(&[1]);
    assert_eq!(trivial.coset_unrank(&0.into()).unwrap(), Some(vec![0]));
    assert_eq!(trivial.coset_unrank(&1.into()).unwrap(), None);
    let mut h = PermGroup::from_gens(vec![vec![1, 0, 2]]);
    let mut s3 = named::symmetric_group(3);
    assert!(!h.is_normal(&mut s3, true).unwrap());
    assert!(h.is_abelian());
    assert!(!h.is_normal(&mut s3, true).unwrap());
}

#[test]
fn empty_cycle_keeps_the_requested_degree() {
    let c = Cycle::default();
    assert_eq!(c.list(Some(0)).unwrap(), Vec::<usize>::new());
    for n in 1..8 {
        assert_eq!(c.list(Some(n)).unwrap(), perm::identity(n as usize));
    }
    assert!(c.list(None).is_err());
}

#[test]
fn modified_coset_preimages_respect_relations_and_membership() {
    let a = Word::generator(0);
    let b = Word::generator(1);
    let ab = a.mul(&b);
    let rels = vec![a.pow(2), b.pow(2), ab.pow(3)];
    // S3 = <a,b | a^2=b^2=(ab)^3=1>. The image <ab> is A3.
    let mut table = CosetTable::new(2, rels, vec![ab.clone()], 4096);
    assert_eq!(table.p_p[&0], Word::identity());
    table.enumerate_r(None, false, true).unwrap();
    assert_eq!(table.subgroup_word(&ab).unwrap(), Word::generator(0));
    assert!(table.subgroup_word(&a).is_err());
    assert!(table.subgroup_word(&a.pow(2)).unwrap().is_identity());
}

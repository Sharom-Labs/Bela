use bela_physics::constants::{DEFAULT_EDITION, edition, lookup};

#[test]
fn si_definitions_use_complete_decimals_and_published_units() {
    for (alias, value, unit) in [
        ("c", "299792458", "m s^-1"),
        ("h", "6.62607015e-34", "J Hz^-1"),
        ("e", "1.602176634e-19", "C"),
        ("k_B", "1.380649e-23", "J K^-1"),
        ("N_A", "6.02214076e23", "mol^-1"),
        ("delta_nu_Cs", "9192631770", "Hz"),
        ("K_cd", "683", "lm W^-1"),
    ] {
        let entry = lookup(DEFAULT_EDITION, alias).unwrap();
        assert_eq!((entry.value, entry.unit), (value, unit));
        assert_eq!(entry.standard_uncertainty, "0");
        assert!(entry.exact && entry.defined && !entry.truncated);
    }
}

#[test]
fn catalogue_preserves_uncertainty_and_exact_prefixes() {
    let rows = edition("2022").unwrap();
    assert_eq!(rows.len(), 355);
    assert_eq!(rows.iter().filter(|row| row.defined).count(), 7);
    assert_eq!(rows.iter().filter(|row| row.exact).count(), 81);
    assert_eq!(rows.iter().filter(|row| row.truncated).count(), 62);
    for row in rows {
        assert_eq!(row.exact, row.standard_uncertainty == "0");
        assert_eq!(row.truncated, row.value.contains("..."));
    }
    let g = lookup("2022", "G").unwrap();
    assert_eq!(g.value, "6.67430e-11");
    assert_eq!(g.standard_uncertainty, "0.00015e-11");
    assert_eq!(g.unit, "m^3 kg^-1 s^-2");
    assert!(!g.exact && !g.defined);
    assert_eq!(lookup("2022", "α").unwrap().unit, "");
    let hbar = lookup("2022", "ℏ").unwrap();
    assert!(hbar.exact && hbar.truncated && !hbar.defined);
    assert_eq!(hbar.unit, "J s");
    assert_eq!(lookup("2022", " PLANCK CONSTANT "), lookup("2022", "h"));
    assert_eq!(lookup("2022", "g"), None);
    assert_eq!(lookup("2018", "G"), None);
}

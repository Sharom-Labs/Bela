fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(
        out.join("typed_core.rs"),
        bela_operation_schema::rust_projections(),
    )
    .unwrap();
}

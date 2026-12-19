fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo output"));
    std::fs::write(
        out.join("typed_python.rs"),
        bela_operation_schema::python_projections(),
    )
    .expect("write generated native Python facade");
}

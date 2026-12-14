use std::path::Path;

#[path = "../../src/quarto_schema_build.rs"]
mod quarto_schema_build;

fn main() -> std::io::Result<()> {
    let out_dir = std::env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR");
    quarto_schema_build::compress_quarto_schema(
        Path::new("../../assets/quarto-schema/schema.json"),
        Path::new(&out_dir),
    )
}

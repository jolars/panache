use std::fs;
use std::io::Result;
use std::path::Path;

// Embed the compressed schema to keep the executable small.
pub fn compress_quarto_schema(source: &Path, out_dir: &Path) -> Result<()> {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    println!("cargo:rerun-if-changed={}", source.display());
    let json = fs::read(source)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&json)?;
    let compressed = encoder.finish()?;
    fs::write(out_dir.join("quarto-schema.json.gz"), compressed)?;
    Ok(())
}

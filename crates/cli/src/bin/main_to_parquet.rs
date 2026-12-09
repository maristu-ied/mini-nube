use anyhow::Result;
use clap::Parser;
use mini_nube_db_to_parquet::export_all_types;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about = "Exporta telemetría y eventos Mini Nube a Parquet"
)]
struct Args {
    /// Ruta de la base de datos SQLite existente
    #[arg(long)]
    db_path: PathBuf,

    /// Directorio de salida existente
    #[arg(long)]
    output_path: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let files = export_all_types(&args.db_path, &args.output_path)?;
    println!("Exportados {files} ficheros Parquet.");
    Ok(())
}

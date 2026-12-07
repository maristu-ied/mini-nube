use mini_nube_csv::CsvError;
use mini_nube_db::DbError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IngestError {
    #[error("Error de CSV: {0}")]
    Csv(#[from] CsvError),

    #[error(transparent)]
    Db(#[from] DbError),

    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("Error de formato en ruta: {0}")]
    Path(String),
}

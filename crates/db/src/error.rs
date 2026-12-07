use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("Error de SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("Fichero o directorio no encontrado: {0}")]
    NotFound(String),

    #[error("Error de formato en ruta: {0}")]
    PathError(String),

    #[error("Esquema incompatible: la tabla {0} no contiene la columna plant_id")]
    MissingPlantId(String),
}

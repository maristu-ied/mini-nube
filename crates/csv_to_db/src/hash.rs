use std::path::Path;

use mini_nube_db::{get_last_hash, DataTable};
use rusqlite::Connection;

use crate::error::IngestError;

/// Calcula el hash MD5 del contenido del fichero.
pub fn file_hash(path: &Path) -> Result<String, IngestError> {
    let content = std::fs::read(path)?;
    Ok(format!("{:x}", md5::compute(content)))
}

/// Nombre y hash de un fichero pendiente de ingestar.
pub(crate) struct PendingFile {
    pub file_name: String,
    pub hash: String,
}

/// Devuelve el fichero a procesar, o `None` si su hash coincide con el de la última ingesta
/// y no se fuerza la reingesta.
pub(crate) fn pending_file(
    conn: &Connection,
    path: &Path,
    plant_id: &str,
    ncu_id: &str,
    table: DataTable,
    force: bool,
) -> Result<Option<PendingFile>, IngestError> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();

    let hash = file_hash(path)?;
    if !force
        && get_last_hash(conn, plant_id, ncu_id, &file_name, table.table_name())?.as_deref()
            == Some(hash.as_str())
    {
        return Ok(None);
    }
    Ok(Some(PendingFile { file_name, hash }))
}

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::DbError;

/// Devuelve el id del dispositivo, creándolo si no existe.
pub fn get_or_create_device(
    conn: &Connection,
    plant_id: &str,
    ncu_id: &str,
    tipo: &str,
    device_id: &str,
) -> Result<i64, DbError> {
    let mut stmt = conn.prepare_cached(
        "SELECT id FROM dispositivos WHERE plant_id = ? AND ncu_id = ? AND tipo = ? AND device_id = ?",
    )?;
    let row: Option<i64> = stmt
        .query_row(params![plant_id, ncu_id, tipo, device_id], |r| r.get(0))
        .optional()?;

    if let Some(id) = row {
        return Ok(id);
    }

    conn.execute(
        "INSERT INTO dispositivos (plant_id, ncu_id, tipo, device_id) VALUES (?, ?, ?, ?)",
        params![plant_id, ncu_id, tipo, device_id],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Cuenta cuántos de los timestamps dados ya existen en la tabla para el dispositivo_id.
pub fn count_existing(
    conn: &Connection,
    table: &str,
    device_row_id: i64,
    timestamps: &[i64],
) -> Result<usize, DbError> {
    if timestamps.is_empty() {
        return Ok(0);
    }

    let mut total = 0;
    // Lotes de 900 para no exceder el límite de variables bind de SQLite
    for chunk in timestamps.chunks(900) {
        let placeholders = chunk.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "SELECT COUNT(*) FROM {} WHERE dispositivo_id = ? AND timestamp IN ({})",
            table, placeholders
        );
        let mut stmt = conn.prepare(&sql)?;

        let mut params_vec: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(chunk.len() + 1);
        params_vec.push(&device_row_id);
        for ts in chunk {
            params_vec.push(ts);
        }

        let count: usize = stmt.query_row(rusqlite::params_from_iter(params_vec), |r| r.get(0))?;
        total += count;
    }

    Ok(total)
}

/// Cuenta cuántos eventos ya existen en ncu_event_log.
pub fn count_existing_events(
    conn: &Connection,
    device_row_id: i64,
    events: &[(i64, &str)],
) -> Result<usize, DbError> {
    if events.is_empty() {
        return Ok(0);
    }

    let mut stmt = conn.prepare_cached(
        "SELECT 1 FROM ncu_event_log WHERE dispositivo_id = ? AND timestamp = ? AND evento = ?",
    )?;

    let mut total = 0;
    for (ts, ev) in events {
        let exists: Option<i64> = stmt
            .query_row(params![device_row_id, ts, ev], |r| r.get(0))
            .optional()?;
        if exists.is_some() {
            total += 1;
        }
    }

    Ok(total)
}

/// Datos de una ingesta a registrar en `ingesta_log`.
#[derive(Debug, Clone, Copy)]
pub struct IngestionLogEntry<'a> {
    pub plant_id: &'a str,
    pub ncu_id: &'a str,
    pub file_name: &'a str,
    pub data_type: &'a str,
    pub new_rows: usize,
    pub updated_rows: usize,
    pub start_timestamp: Option<i64>,
    pub end_timestamp: Option<i64>,
    pub hash: &'a str,
}

/// Registra la ingesta en la tabla `ingesta_log`.
pub fn log_ingestion(conn: &Connection, entry: &IngestionLogEntry) -> Result<(), DbError> {
    conn.execute(
        r#"
        INSERT OR REPLACE INTO ingesta_log
           (plant_id, ncu_id, fichero, tipo_datos, filas_insertadas, filas_nuevas, filas_actualizadas,
            timestamp_inicio, timestamp_fin, hash)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            entry.plant_id,
            entry.ncu_id,
            entry.file_name,
            entry.data_type,
            (entry.new_rows + entry.updated_rows) as i64,
            entry.new_rows as i64,
            entry.updated_rows as i64,
            entry.start_timestamp,
            entry.end_timestamp,
            entry.hash,
        ],
    )?;
    Ok(())
}

/// Devuelve el hash de la última ingesta registrada para ese fichero, si existe.
pub fn get_last_hash(
    conn: &Connection,
    plant_id: &str,
    ncu_id: &str,
    file_name: &str,
    data_type: &str,
) -> Result<Option<String>, DbError> {
    let mut stmt = conn.prepare_cached(
        r#"
        SELECT hash FROM ingesta_log
        WHERE plant_id = ? AND ncu_id = ? AND fichero = ? AND tipo_datos = ?
        ORDER BY id DESC LIMIT 1
        "#,
    )?;
    let hash: Option<Option<String>> = stmt
        .query_row(params![plant_id, ncu_id, file_name, data_type], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(hash.flatten())
}

/// Información de resumen de una tabla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSummary {
    pub name: String,
    pub row_count: usize,
}

/// Obtiene el listado de tablas y su número de filas.
pub fn get_table_summaries(conn: &Connection) -> Result<Vec<TableSummary>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let table_names: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;

    let mut summaries = Vec::new();
    for name in table_names {
        let sql = format!("SELECT COUNT(*) FROM \"{}\"", name.replace('"', "\"\""));
        let count: usize = conn.query_row(&sql, [], |r| r.get(0))?;
        summaries.push(TableSummary {
            name,
            row_count: count,
        });
    }

    Ok(summaries)
}

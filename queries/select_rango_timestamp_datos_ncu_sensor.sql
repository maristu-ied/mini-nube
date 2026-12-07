-- Rango temporal de toda la tabla; fechas de texto en UTC y diferencia en días.
SELECT
    MIN(timestamp) AS timestamp_minimo,
    datetime(MIN(timestamp), 'unixepoch') AS timestamp_minimo_str,
    MAX(timestamp) AS timestamp_maximo,
    datetime(MAX(timestamp), 'unixepoch') AS timestamp_maximo_str,
    (MAX(timestamp) - MIN(timestamp)) / 86400.0 AS diferencia_dias
FROM datos_ncu_sensor;

-- Sustituye 'PLANT_A' y 'NCU_001' por la planta y NCU que quieras consultar.
-- Descomenta los filtros opcionales y edita sus valores cuando los necesites.
SELECT *
FROM v_datos_tcu
WHERE plant_id = 'PLANT_A'
  AND ncu_id = 'NCU_001'
  -- AND tcu_id = 'TCU_001'
  -- AND timestamp >= 1767225600 -- 2026-01-01 00:00:00 UTC (incluido)
  -- AND timestamp < 1767312000  -- 2026-01-02 00:00:00 UTC (excluido)
ORDER BY timestamp;

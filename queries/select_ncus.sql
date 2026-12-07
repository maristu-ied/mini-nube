-- Sustituye 'PLANT_A' por el identificador de la planta.
SELECT plant_id, ncu_id
FROM v_ncus
WHERE plant_id = 'PLANT_A'
ORDER BY ncu_id;

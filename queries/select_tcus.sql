-- Sustituye 'PLANT_A' y 'NCU_001' por la planta y NCU que quieras consultar.
SELECT plant_id, ncu_id, tcu_id
FROM v_tcus
WHERE plant_id = 'PLANT_A'
  AND ncu_id = 'NCU_001'
ORDER BY tcu_id;

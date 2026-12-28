-- Read-only check for days written before the server enforced the wire pattern.
-- A NULL sequence identifies the snapshot, including days from a pruned log.
WITH days(seq, day) AS (
    SELECT seq, json_extract(amount.value, '$.day')
    FROM operation_log, json_each(operation, CASE json_extract(operation, '$.change._tag')
        WHEN 'RecordListening' THEN '$.change.amounts'
        WHEN 'ReportPosition' THEN '$.change.listening'
    END) AS amount
    UNION ALL
    SELECT NULL, day.key
    FROM setting, json_each(setting.value) AS day
    WHERE setting.key = 'listeningLog'
)
SELECT DISTINCT seq
FROM days
WHERE day IS NULL OR length(CAST(day AS BLOB)) <> 10
   OR day NOT GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]';

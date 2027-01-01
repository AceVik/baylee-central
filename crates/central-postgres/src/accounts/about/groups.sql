WITH clock AS (SELECT (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date AS today),
people AS (
    SELECT p.account_id, p.country, p.page_language, p.source, p.campaign, p.referring_host,
        p.system, p.first_sign_in, extract(year FROM age(today, p.birth)) AS years,
        (a.created_at AT TIME ZONE 'UTC')::date AS made, today
    FROM central_identity.account_about p JOIN central_identity.accounts a ON a.id=p.account_id
    CROSS JOIN clock
    WHERE a.credential IS NOT NULL AND p.registered_by='website'
      AND (a.created_at AT TIME ZONE 'UTC')::date BETWEEN today - ($1 - 1) AND today
), visits AS (
    SELECT p.*, to_char(date_trunc('week',made::timestamp),'YYYY-MM-DD') AS week,
        days.d1, days.d7, days.d30, days.total,
        EXISTS(SELECT 1 FROM central_identity.ranked_matches m
            WHERE (m.account_a=p.account_id OR m.account_b=p.account_id)
            AND m.state IN ('playing','finished')) AS played
    FROM people p CROSS JOIN LATERAL (
        SELECT bool_or(day=made+1) AS d1, bool_or(day=made+7) AS d7,
               bool_or(day=made+30) AS d30, count(*) AS total
        FROM central_identity.account_days WHERE account_id=p.account_id AND day BETWEEN made AND today
    ) days
), grouped AS (
    SELECT dimension, value, count(*) FILTER (WHERE reached) AS n
    FROM visits CROSS JOIN LATERAL (VALUES
        ('country', country, true), ('language', page_language, true), ('source', source, true),
        ('campaign', campaign, true), ('host', referring_host, true), ('system', system, true),
        ('age', CASE WHEN years IS NULL THEN NULL WHEN years<18 THEN '13–17'
              WHEN years<25 THEN '18–24' WHEN years<35 THEN '25–34' WHEN years<45 THEN '35–44'
              WHEN years<55 THEN '45–54' ELSE '55+' END, true),
        ('week', week, true), ('day1', week, d1), ('day7', week, d7), ('day30', week, d30),
        ('registered', NULL, true), ('signed_in', NULL, first_sign_in IS NOT NULL),
        ('played', NULL, played), ('fifth', NULL, total>=5)
    ) AS groups(dimension,value,reached)
    GROUP BY dimension,value
), numbered AS (
    SELECT *,row_number() OVER (PARTITION BY dimension ORDER BY n DESC,value) AS position
    FROM grouped
)
SELECT dimension,value,n FROM numbered WHERE position<=256 ORDER BY dimension,position

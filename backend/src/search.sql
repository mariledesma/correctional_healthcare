SELECT (to_jsonb(f)-'fingerprint')||jsonb_build_object('city',a.city,'country',a.country,
 'stale',f.last_seen < now()-interval '6 hours') FROM flight_price_observation f JOIN airport a ON a.code=f.destination
WHERE f.provider=$1 AND f.origin=$2 AND f.trip=$3
AND ($9 OR (f.departure>=CURRENT_DATE AND f.last_seen>now()-interval '48 hours'))
AND ($4 IN ('','anywhere') OR a.code=upper($4) OR lower(a.city)=$4 OR lower(a.country)=$4 OR lower(a.iso)=$4
 OR lower(a.state)=$4 OR lower(a.name) LIKE '%'||replace(replace($4,'%','\%'),'_','\_')||'%'
 OR a.region=CASE $4 WHEN 'europe' THEN 'EU' WHEN 'asia' THEN 'AS' WHEN 'north america' THEN 'NA' WHEN 'south america' THEN 'SA' WHEN 'africa' THEN 'AF' WHEN 'oceania' THEN 'OC' END
 OR ($4 IN ('san francisco','bay area') AND a.code IN ('SFO','OAK','SJC'))
 OR ($4='tokyo' AND a.code IN ('NRT','HND')) OR ($4='shanghai' AND a.code IN ('SHA','PVG')))
AND ($5='' OR f.departure=nullif($5,'')::date) AND ($6='' OR f."returning"=nullif($6,'')::date)
AND ($7='' OR f.price<=nullif($7,'')::bigint) AND ($8='' OR f.stops<=nullif($8,'')::integer)
ORDER BY f.fetched_at DESC
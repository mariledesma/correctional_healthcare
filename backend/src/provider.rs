use super::*;
use chrono::DateTime;
const URL: &str = "https://api.travelpayouts.com/aviasales/v3/prices_for_dates";
fn date(v: &Value) -> Option<NaiveDate> {
    let s = v.as_str()?;
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.date_naive())
        .ok()
        .or_else(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}
fn number(v: &Value) -> Option<i32> {
    i32::try_from(v.as_u64()?).ok()
}
fn normalize(v: &Value, q: &Search) -> Option<Value> {
    let depart = date(&v["departure_at"])?;
    let ret = date(&v["return_at"]);
    if (q.trip == "round") != ret.is_some()
        || ret.is_some_and(|r| r < depart)
        || depart < Utc::now().date_naive()
        || (!v["return_at"].is_null() && ret.is_none())
    {
        return None;
    }
    let origin = v["origin_airport"].as_str().or(v["origin"].as_str())?;
    let dest = v["destination_airport"]
        .as_str()
        .or(v["destination"].as_str())?;
    let price = number(&v["price"])?;
    if origin != q.origin
        || dest == origin
        || dest.len() != 3
        || price == 0
        || !v
            .get("currency")
            .is_none_or(|c| c.as_str().is_some_and(|c| c.eq_ignore_ascii_case("usd")))
    {
        return None;
    }
    let mut stops = number(&v["transfers"]);
    if ret.is_some() {
        stops = stops
            .zip(number(&v["return_transfers"]))
            .map(|(a, b)| a.max(b))
    }
    let duration = number(&v["duration"])
        .or_else(|| {
            if ret.is_none() {
                number(&v["duration_to"])
            } else {
                None
            }
        })
        .filter(|m| *m > 0);
    let observed = v["found_at"]
        .as_str()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|d| d.to_rfc3339());
    Some(
        json!({"destination":dest,"departure":depart.to_string(),"returning":ret.map(|r|r.to_string()),"price":price,"airline":v["airline"].as_str(),"stops":stops,"duration":duration,"observed_at":observed}),
    )
}
fn fixture(q: &Search) -> Vec<Value> {
    let today = Utc::now().date_naive();
    [("SFO",249,0,290),("OAK",218,1,388),("SJC",275,1,390),("NRT",840,1,930),("PVG",930,2,1100),("LHR",510,0,490),("CDG",488,1,610),("JFK",154,0,140),("MIA",138,0,135),("DEN",186,0,175),("BNA",199,1,260)].iter().enumerate().filter_map(|(i,&(d,p,n,m))|{
 if d==q.origin|| (q.origin!="BNA"&&d!="BNA"){return None}
 let day=today+chrono::Days::new(24+i as u64*3);
 Some(json!({"origin_airport":q.origin,"destination_airport":d,"price":if q.trip=="round"{p}else{p*3/5},"currency":"USD","departure_at":day.to_string(),"return_at":(q.trip=="round").then(||(day+chrono::Days::new(7)).to_string()),"transfers":n,"return_transfers":n,"duration":if q.trip=="round"{m*2}else{m}}))
 }).collect()
}
async fn fetch(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    q: &Search,
    dest: &str,
) -> Result<Vec<Value>, &'static str> {
    let mut params = vec![
        ("origin", q.origin.as_str()),
        ("currency", "usd"),
        ("market", "us"),
        ("sorting", "price"),
        ("limit", "100"),
        ("one_way", if q.trip == "round" { "false" } else { "true" }),
    ];
    if !dest.is_empty() {
        params.push(("destination", dest))
    } else {
        params.push(("unique", "true"))
    }
    if !q.depart.is_empty() {
        params.push(("departure_at", &q.depart))
    }
    if !q.returning.is_empty() {
        params.push(("return_at", &q.returning))
    }
    let res = client
        .get(url)
        .header("X-Access-Token", token)
        .query(&params)
        .send()
        .await
        .map_err(|_| "network")?;
    if res.status().as_u16() == 429 {
        return Err("rate_limited");
    }
    if res.status().is_server_error() {
        return Err("network");
    }
    if !res.status().is_success() {
        return Err("rejected");
    }
    let body: Value = res.json().await.map_err(|_| "invalid_response")?;
    if body["success"] != true
        || !body
            .get("currency")
            .is_none_or(|c| c.as_str().is_some_and(|v| v.eq_ignore_ascii_case("usd")))
    {
        return Err("invalid_response");
    }
    body["data"].as_array().cloned().ok_or("invalid_response")
}
pub(super) async fn refresh(s: &AppState, q: &Search) -> ApiResult<String> {
    let _guard = s.gate.lock().await;
    let dest = q.destination.trim().to_uppercase();
    let city_code: Option<String> = sqlx::query_scalar(
        "SELECT code FROM airport WHERE upper(city)=$1 ORDER BY kind,code LIMIT 1",
    )
    .bind(&dest)
    .fetch_optional(&s.pool)
    .await?;
    let dest = match dest.as_str() {
        "SAN FRANCISCO" | "BAY AREA" => "SFO",
        "TOKYO" => "TYO",
        "SHANGHAI" => "SHA",
        v if v.len() == 3 && v.bytes().all(|b| b.is_ascii_uppercase()) => v,
        _ => city_code.as_deref().unwrap_or(""),
    };
    let scope = if s.token.is_none() {
        format!("demo:{}:{}", q.origin, q.trip)
    } else {
        format!(
            "v3:{}:{}:{}:{}:{}",
            q.origin, q.trip, dest, q.depart, q.returning
        )
    };
    if let Some((status,))=sqlx::query_as::<_,(String,)>("SELECT status FROM ingestion_run WHERE scope=$1 AND started_at>now()-CASE WHEN status='ok' THEN interval '6 hours' ELSE interval '15 minutes' END ORDER BY id DESC LIMIT 1").bind(&scope).fetch_optional(&s.pool).await?{return Ok(status)}
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO ingestion_run(scope,status) VALUES($1,'running') RETURNING id",
    )
    .bind(&scope)
    .fetch_one(&s.pool)
    .await?;
    let result = if let Some(token) = &s.token {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(7))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        tokio::time::sleep(Duration::from_millis(250)).await;
        let mut r = fetch(&client, URL, token, q, dest).await;
        if matches!(r, Err("network")) {
            tokio::time::sleep(Duration::from_secs(2)).await;
            r = fetch(&client, URL, token, q, dest).await
        }
        r
    } else {
        Ok(fixture(q))
    };
    let mut count = 0;
    let mut status = "empty";
    if let Ok(data) = result {
        let mut tx = s.pool.begin().await?;
        for raw in data.iter().take(100) {
            let Some(f) = normalize(raw, q) else { continue };
            let fp = auth::digest(&format!("{}:{}:{}:{}", s.source(), q.origin, q.trip, f));
            count+=sqlx::query(r#"INSERT INTO flight_price_observation(fingerprint,provider,origin,destination,trip,departure,"returning",price,currency,airline,stops,duration,observed_at)
 SELECT $1,$2,$3,code,$4,($5::jsonb->>'departure')::date,($5::jsonb->>'returning')::date,($5::jsonb->>'price')::bigint,'USD',$5->>'airline',($5::jsonb->>'stops')::int,($5::jsonb->>'duration')::int,($5::jsonb->>'observed_at')::timestamptz
 FROM airport WHERE code=($5::jsonb->>'destination') ON CONFLICT(fingerprint) DO UPDATE SET last_seen=now()"#).bind(fp).bind(s.source()).bind(&q.origin).bind(&q.trip).bind(f).execute(&mut *tx).await?.rows_affected() as i32;
        }
        tx.commit().await?;
        if count > 0 {
            status = "ok"
        }
    } else if let Err(reason) = result {
        status = reason
    }
    sqlx::query("UPDATE ingestion_run SET status=$1,finished_at=now(),received=$2 WHERE id=$3")
        .bind(status)
        .bind(count)
        .bind(id)
        .execute(&s.pool)
        .await?;
    tracing::info!(status, count, "Fare refresh");
    Ok(status.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Search {
        Search {
            origin: "BNA".into(),
            trip: "round".into(),
            ..Default::default()
        }
    }
    #[test]
    fn fields() {
        let mut q = sample();
        let mut v = fixture(&q)[0].clone();
        assert_eq!(normalize(&v, &q).unwrap()["price"], 249);
        v["transfers"] = Value::Null;
        assert!(normalize(&v, &q).unwrap()["stops"].is_null());
        v["currency"] = json!("rub");
        assert!(normalize(&v, &q).is_none());
        v["currency"] = json!("USD");
        q.trip = "oneway".into();
        assert!(normalize(&v, &q).is_none());
        assert!(normalize(&Value::Null, &q).is_none())
    }
    #[test]
    fn dates() {
        let mut q = sample();
        q.depart = "2099-02-30".into();
        assert!(q.validate().is_err());
        q.depart = "2099-01-10".into();
        q.returning = "2099-01-01".into();
        assert!(q.validate().is_err())
    }
    #[test]
    fn ranking() {
        let a = json!({"price":120,"stops":0,"duration":120});
        let b = json!({"price":90,"stops":1,"duration":200});
        assert!(score(&a, "best") < score(&b, "best"));
        assert!(score(&a, "price") > score(&b, "price"));
        assert_eq!(score(&json!({"price":1}), "duration"), i64::MAX)
    }
    #[tokio::test]
    async fn timeout() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let c = reqwest::Client::builder()
            .timeout(Duration::from_millis(50))
            .build()
            .unwrap();
        assert_eq!(
            fetch(
                &c,
                &format!("http://{}", l.local_addr().unwrap()),
                "test",
                &sample(),
                ""
            )
            .await
            .unwrap_err(),
            "network"
        )
    }
}

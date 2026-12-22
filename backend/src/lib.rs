pub mod auth;
mod error;
mod provider;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, Method, StatusCode},
    routing::{delete, get},
};
use chrono::{NaiveDate, Utc};
use error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use tokio::sync::Mutex;
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};
type Reply = ApiResult<Json<Value>>;
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    ttl: Duration,
    redis: Option<redis::Client>,
    gate: Arc<Mutex<()>>,
    token: Option<String>,
}
impl AppState {
    pub fn new(pool: PgPool, ttl: Duration) -> Self {
        Self {
            pool,
            ttl,
            redis: None,
            gate: Default::default(),
            token: std::env::var("TRAVELPAYOUTS_API_TOKEN")
                .ok()
                .filter(|t| !t.trim().is_empty()),
        }
    }
    pub fn with_redis(mut self, url: Option<&str>) -> Result<Self, redis::RedisError> {
        self.redis = url.map(redis::Client::open).transpose()?;
        Ok(self)
    }
    fn source(&self) -> &'static str {
        if self.token.is_some() {
            "Aviasales / Travelpayouts"
        } else {
            "Demo fixture"
        }
    }
    async fn cache(&self, key: &str, value: Option<&Value>) -> Option<Value> {
        let client = self.redis.as_ref()?;
        tokio::time::timeout(Duration::from_millis(350), async {
            let mut c = client.get_multiplexed_async_connection().await.ok()?;
            if let Some(v) = value {
                if self.ttl.as_secs() > 0 {
                    redis::cmd("SETEX")
                        .arg(key)
                        .arg(self.ttl.as_secs())
                        .arg(v.to_string())
                        .query_async::<()>(&mut c)
                        .await
                        .ok()?;
                }
                None
            } else {
                let raw: String = redis::cmd("GET").arg(key).query_async(&mut c).await.ok()?;
                serde_json::from_str(&raw).ok()
            }
        })
        .await
        .ok()
        .flatten()
    }
}
pub async fn import(pool: &PgPool) -> Result<(), sqlx::Error> {
    let data: Value = serde_json::from_str(include_str!("../airports.json")).unwrap();
    let mut tx = pool.begin().await?;
    sqlx::query(include_str!("import.sql"))
        .bind(&data)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO city SELECT * FROM jsonb_to_recordset($1::jsonb->'places') AS p(city text,state text,country text,lat float8,lon float8) ON CONFLICT(city,state,country) DO UPDATE SET lat=excluded.lat,lon=excluded.lon").bind(&data).execute(&mut *tx).await?;
    tx.commit().await
}
pub fn router(state: AppState, origins: Vec<HeaderValue>) -> Router {
    let protected = Router::new()
        .route("/preferences", get(prefs).put(update))
        .route("/saved-searches", get(saved).post(save))
        .route("/saved-searches/{id}", delete(remove))
        .route("/auth/me", get(auth::me))
        .route("/auth/logout", axum::routing::post(auth::logout))
        .route("/auth/password", axum::routing::post(auth::change_password))
        .route("/auth/users", get(auth::users).post(auth::create_user))
        .route("/auth/users/{id}", axum::routing::patch(auth::change_user))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::protect,
        ));
    Router::new()
        .merge(protected)
        .route("/airports/search", get(airports))
        .route("/airports/nearby", get(airports))
        .route("/flights/discover", get(flights))
        .route("/flights/search", get(flights))
        .route("/flights/price-history", get(flights))
        .route("/", get(|| async { Json(json!({"message":"AviusNow"})) }))
        .route("/health", get(health))
        .route("/auth/login", axum::routing::post(auth::login))
        .layer(
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::DELETE,
                    Method::PATCH,
                ])
                .allow_headers([
                    axum::http::header::CONTENT_TYPE,
                    axum::http::header::AUTHORIZATION,
                ]),
        )
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
async fn health(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    sqlx::query("SELECT 1").execute(&state.pool).await?;
    Ok(Json(json!({"status":"healthy"})))
}

#[derive(Deserialize)]
struct Lookup {
    q: String,
}
async fn airports(State(s): State<AppState>, Query(l): Query<Lookup>) -> Reply {
    let q = l.q.trim().to_lowercase();
    if q.len() < 2 || q.len() > 100 {
        return Err(ApiError::invalid("Enter a city, state or airport code"));
    }
    let key = format!("avius:air:v1:{q}");
    if let Some(v) = s.cache(&key, None).await {
        return Ok(Json(v));
    }
    let (town, state) = q.split_once(',').unwrap_or((&q, ""));
    let rows:Vec<Value>=sqlx::query_scalar(r#"WITH points AS (
 SELECT location FROM airport WHERE code=upper($1)
 UNION ALL SELECT ST_SetSRID(ST_MakePoint(lon,lat),4326)::geography FROM city WHERE lower(city)=$2 AND ($3='' OR lower(state)=$3 OR lower(country)=$3 OR ($3='tn' AND state='Tennessee'))
 ), matches AS (
 SELECT a.code,min(ST_Distance(a.location,p.location)) distance FROM points p JOIN airport a ON ST_DWithin(a.location,p.location,250000) GROUP BY a.code)
 SELECT (to_jsonb(a)-'location')||jsonb_build_object('km',round((distance/1000)::numeric,1)) FROM airport a LEFT JOIN matches USING(code)
 WHERE distance IS NOT NULL OR strpos(lower(a.city||' '||a.name),$1)>0 OR a.code=upper($1)
 ORDER BY (a.code=upper($1)) DESC, distance NULLS LAST,kind,code LIMIT 16"#).bind(&q).bind(town.trim()).bind(state.trim()).fetch_all(&s.pool).await?;
    let v = json!(rows);
    s.cache(&key, Some(&v)).await;
    Ok(Json(v))
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
struct Search {
    origin: String,
    destination: String,
    trip: String,
    depart: String,
    returning: String,
    budget: String,
    stops: String,
    priority: String,
}
impl Search {
    fn validate(&self) -> ApiResult<()> {
        let date = |v: &str| {
            NaiveDate::parse_from_str(v, "%Y-%m-%d")
                .is_ok_and(|d| d >= Utc::now().date_naive() && d.to_string() == v)
        };
        if self.origin.len() != 3
            || !self.origin.bytes().all(|c| c.is_ascii_uppercase())
            || self.destination.len() > 100
            || !matches!(self.trip.as_str(), "oneway" | "round")
            || (!self.depart.is_empty() && !date(&self.depart))
            || (!self.returning.is_empty()
                && (self.trip != "round" || !date(&self.returning) || self.returning < self.depart))
            || (!self.budget.is_empty() && !self.budget.parse::<i32>().is_ok_and(|v| v > 0))
            || !matches!(self.stops.as_str(), "" | "0" | "1" | "2")
            || !matches!(
                self.priority.as_str(),
                "" | "price" | "nonstop" | "duration" | "best"
            )
        {
            return Err(ApiError::invalid(
                "Check airport, dates, trip type, budget and ranking",
            ));
        }
        Ok(())
    }
}
#[derive(Deserialize, Serialize)]
struct Preferences {
    home: String,
    favorites: Vec<String>,
    search: Search,
}
async fn prefs(State(s): State<AppState>, Extension(u): Extension<auth::User>) -> Reply {
    Ok(Json(
        sqlx::query_scalar("SELECT settings FROM user_preferences WHERE user_id=$1")
            .bind(u.id)
            .fetch_optional(&s.pool)
            .await?
            .unwrap_or(Value::Null),
    ))
}
async fn update(
    State(s): State<AppState>,
    Extension(u): Extension<auth::User>,
    Json(p): Json<Preferences>,
) -> Reply {
    p.search.validate()?;
    if p.home.len() > 120 || p.favorites.len() > 40 || p.favorites.iter().any(|v| v.len() > 100) {
        return Err(ApiError::invalid("Check home and favorites"));
    }
    let mut tx = auth::transaction(&s.pool, &u.id).await?;
    sqlx::query("INSERT INTO user_preferences VALUES($1,$2,$3) ON CONFLICT(user_id) DO UPDATE SET origin=excluded.origin,settings=excluded.settings").bind(&u.id).bind(&p.search.origin).bind(json!(p)).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!(p)))
}
async fn saved(State(s): State<AppState>, Extension(u): Extension<auth::User>) -> Reply {
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'search',criteria) FROM saved_search WHERE user_id=$1 ORDER BY id DESC").bind(u.id).fetch_all(&s.pool).await?;
    Ok(Json(json!(rows)))
}
async fn save(
    State(s): State<AppState>,
    Extension(u): Extension<auth::User>,
    Json(q): Json<Search>,
) -> Reply {
    q.validate()?;
    let mut tx = auth::transaction(&s.pool, &u.id).await?;
    sqlx::query(
        "INSERT INTO saved_search(user_id,origin,criteria) VALUES($1,$2,$3) ON CONFLICT DO NOTHING",
    )
    .bind(&u.id)
    .bind(&q.origin)
    .bind(json!(q))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!(q)))
}
async fn remove(
    State(s): State<AppState>,
    Extension(u): Extension<auth::User>,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let mut tx = auth::transaction(&s.pool, &u.id).await?;
    if sqlx::query("DELETE FROM saved_search WHERE id=$1 AND user_id=$2")
        .bind(id)
        .bind(&u.id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 0
    {
        return Err(ApiError::missing());
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
fn score(f: &Value, priority: &str) -> i64 {
    let price = f["price"].as_i64().unwrap();
    let stops = f["stops"].as_i64();
    let mins = f["duration"].as_i64();
    match priority {
        "duration" => mins.unwrap_or(i64::MAX),
        "nonstop" => stops.unwrap_or(i64::MAX),
        "best" => match (stops, mins) {
            (Some(n), Some(m)) => price * 6 + n * 300 + m,
            _ => i64::MAX,
        },
        _ => price,
    }
}
async fn flights(
    State(s): State<AppState>,
    Query(mut q): Query<Search>,
    uri: axum::http::Uri,
) -> Reply {
    if q.trip.is_empty() {
        q.trip = "round".into()
    }
    q.validate()?;
    if !sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT FROM airport WHERE code=$1)")
        .bind(&q.origin)
        .fetch_one(&s.pool)
        .await?
    {
        return Err(ApiError::invalid("Select a scheduled-service airport"));
    }
    let history = uri.path().ends_with("price-history");
    let key = format!(
        "avius:v2:{}:{}",
        s.source(),
        auth::digest(&json!(q).to_string())
    );
    if !history && let Some(v) = s.cache(&key, None).await {
        return Ok(Json(v));
    }
    let status = if history {
        "history".into()
    } else {
        provider::refresh(&s, &q).await?
    };
    let dest = q.destination.trim().to_lowercase();
    let mut rows: Vec<Value> = sqlx::query_scalar(include_str!("search.sql"))
        .bind(s.source())
        .bind(&q.origin)
        .bind(&q.trip)
        .bind(dest)
        .bind(&q.depart)
        .bind(&q.returning)
        .bind(&q.budget)
        .bind(&q.stops)
        .bind(history)
        .fetch_all(&s.pool)
        .await?;
    let mut ranking = q.priority.clone();
    if !history {
        if !rows.is_empty() && rows.iter().all(|v| score(v, &ranking) == i64::MAX) {
            ranking = "price".into()
        }
        rows.sort_by_key(|v| (score(v, &ranking), score(v, "price")));
        let mut seen = std::collections::HashSet::new();
        rows.retain(|v| seen.insert(v["destination"].clone()));
    }
    rows.truncate(100);
    let mut out = json!({"fares":rows,"source":s.source(),"status":status,"ranking":ranking,"cached_at":null});
    if !history && status == "ok" && s.redis.is_some() && s.ttl.as_secs() > 0 {
        out["cached_at"] = json!(Utc::now().to_rfc3339());
        s.cache(&key, Some(&out)).await;
        out["cached_at"] = Value::Null;
    }
    Ok(Json(out))
}
pub fn worker(s: AppState) {
    tokio::spawn(async move {
        loop {
            for origin in std::env::var("AVIUS_ORIGINS")
                .unwrap_or_else(|_| "BNA".into())
                .split(',')
                .take(6)
            {
                for trip in ["round", "oneway"] {
                    let q = Search {
                        origin: origin.trim().to_uppercase(),
                        trip: trip.into(),
                        ..Default::default()
                    };
                    if q.validate().is_ok() && provider::refresh(&s, &q).await.is_err() {
                        tracing::warn!("Scheduled refresh failed for {}", q.origin)
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(21600)).await;
        }
    });
}

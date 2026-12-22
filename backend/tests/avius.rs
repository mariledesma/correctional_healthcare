use aviusnow::{AppState, auth, import, router};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use std::time::Duration;
use tower::ServiceExt;

async fn call(
    app: &Router,
    path: &str,
    method: &str,
    body: Value,
    token: &str,
    status: u16,
) -> Value {
    let mut req = Request::builder()
        .uri(path)
        .method(method)
        .header("Content-Type", "application/json");
    if !token.is_empty() {
        req = req.header("Authorization", format!("Bearer {token}"))
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), status, "{path}");
    let bytes = to_bytes(res.into_body(), 1000000).await.unwrap();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}
#[tokio::test]
#[ignore = "requires empty disposable PostGIS database and Redis"]
async fn discovery() {
    assert!(
        std::env::var("TRAVELPAYOUTS_API_TOKEN")
            .unwrap_or_default()
            .is_empty()
    );
    let pool = sqlx::PgPool::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::migrate!().run(&pool).await.unwrap();
    import(&pool).await.unwrap();
    let state = AppState::new(pool.clone(), Duration::from_secs(60))
        .with_redis(Some(&std::env::var("TEST_REDIS_URL").unwrap()))
        .unwrap();
    let app = router(state, vec![]);
    let airports = call(
        &app,
        "/airports/nearby?q=Murfreesboro%2C%20Tennessee",
        "GET",
        Value::Null,
        "",
        200,
    )
    .await;
    assert_eq!(airports[0]["code"], "BNA");
    assert!((25.0..40.0).contains(&airports[0]["km"].as_f64().unwrap()));
    let path = "/flights/search?origin=BNA&destination=San%20Francisco&trip=round";
    let deals = call(&app, path, "GET", Value::Null, "", 200).await;
    assert_eq!(deals["fares"].as_array().unwrap().len(), 3, "{deals}");
    assert_eq!(deals["fares"][0]["destination"], "OAK");
    assert!(call(&app, path, "GET", Value::Null, "", 200).await["cached_at"].is_string());
    sqlx::query("UPDATE ingestion_run SET started_at=now()-interval '8 hours'")
        .execute(&pool)
        .await
        .unwrap();
    call(
        &app,
        "/flights/discover?origin=BNA&trip=round",
        "GET",
        Value::Null,
        "",
        200,
    )
    .await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM flight_price_observation")
            .fetch_one(&pool)
            .await
            .unwrap(),
        10
    );
    assert!(
        sqlx::query("UPDATE flight_price_observation SET price=-1")
            .execute(&pool)
            .await
            .is_err()
    );
    call(&app, "/preferences", "GET", Value::Null, "", 401).await;
    let pass = auth::token();
    auth::bootstrap(&pool, "traveler", pass.clone())
        .await
        .unwrap();
    let login = call(
        &app,
        "/auth/login",
        "POST",
        json!({"username":"traveler","password":pass}),
        "",
        200,
    )
    .await;
    let token = login["access_token"].as_str().unwrap();
    let q = json!({"origin":"BNA","trip":"round"});
    let pref = json!({"search":q,"home":"Nashville","favorites":["Europe"]});
    call(&app, "/preferences", "PUT", pref, token, 200).await;
    assert_eq!(
        call(&app, "/preferences", "GET", Value::Null, token, 200).await["favorites"][0],
        "Europe"
    );
    call(&app, "/saved-searches", "POST", q, token, 200).await;
    let list = call(&app, "/saved-searches", "GET", Value::Null, token, 200).await;
    call(
        &app,
        &format!("/saved-searches/{}", list[0]["id"]),
        "DELETE",
        Value::Null,
        token,
        204,
    )
    .await;
    call(&app, "/auth/logout", "POST", Value::Null, token, 204).await;
    call(&app, "/preferences", "GET", Value::Null, token, 401).await;
}

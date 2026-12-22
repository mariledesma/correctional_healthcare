# AviusNow

Explore recently observed USD fares from a preferred airport. Search without an account, or sign in to keep defaults, favorite destinations and saved searches. Prices and availability can change. This project does not sell tickets, verify availability or send notifications.

## Start locally

Install Docker Desktop with Compose v2 and start Docker. Run from the existing repository root. Keep the existing ignored .env and database password. On a fresh installation only, copy .env.example to .env and set POSTGRES_PASSWORD to a strong URL-safe value, for example the output of `openssl rand -hex 24`.

```sh
docker compose config --quiet
docker compose up -d --build
docker compose ps
curl -fsS http://localhost:8080/api/health
```

Open [AviusNow](http://localhost:8080). Nginx serves the React/Vite build and proxies /api to the Rust service. Allow time for compilation, SQLx migrations, the airport import and the API health check. No separate frontend or worker terminal is needed.

Existing accounts still work. On an installation without an active administrator, run `docker compose exec api /app/api --create-admin` and follow the hidden prompts. Passwords require 12–128 bytes. Sign in with those credentials. Administrators can provision more users through POST /auth/users with username, password and role (viewer, editor or admin). Each authenticated account can manage its own settings and searches. There is no public registration. Sessions use an eight-hour bearer token stored in the browser tab. PostgreSQL holds token hashes and Argon2id password hashes.

## Fares and API access

Without TRAVELPAYOUTS_API_TOKEN the app shows labeled synthetic fixtures. Start with BNA, flexible dates and Anywhere. Other demo origins have only a sample route to BNA. Demo prices are invented for testing and stored separately by source. No token is needed for tests.

1. Create or sign in to a [Travelpayouts account](https://app.travelpayouts.com/). Review your access conditions and find the API token in Profile.
2. Set TRAVELPAYOUTS_API_TOKEN in the ignored root .env. Never use a VITE variable for credentials. Set AVIUS_ORIGINS to up to six comma-separated IATA codes for scheduled refreshes, for example BNA,JFK.
3. Run `docker compose up -d --force-recreate api web`. Check the source label and `docker compose logs --tail=60 api`. A failed provider request never falls back to fixtures.

The backend uses the [Aviasales Data API](https://support.travelpayouts.com/hc/en-us/articles/203956163-Aviasales-Data-API) GET /aviasales/v3/prices_for_dates with X-Access-Token, US market, USD, price sorting and at most 100 rows. The endpoint describes cached searches over the previous 48 hours. Coverage is incomplete. An absent observation timestamp stays unknown. This integration displays research and discovery data only. Review applicable partner terms for your use before public distribution or extended storage. There are no booking links.

The Tokio task in provider.rs and lib.rs refreshes configured origins at startup and every six hours for both trip types. Searches also fill missing scopes. A process-wide mutex and 250 ms spacing bound requests below the documented [600 requests per minute](https://support.travelpayouts.com/hc/en-us/articles/4402565416594-API-rate-limits) for one API instance. A seven-second timeout and one delayed retry cover network and server failures. Empty, rate-limited and failed scopes cool down for 15 minutes. Run one API replica. Empty responses retain previous records. Results fetched over six hours ago are labeled older and excluded after 48 hours. Source observations may already have been older at fetch time.

## Explore and personalize

Enter a municipality with an optional state, such as Murfreesboro, Tennessee, or enter BNA. Check Fly from or select a marker on the Leaflet map. Distance is approximate from an airport in the named municipality. A scheduled-service flag is a useful filter but cannot confirm a particular passenger route. OpenStreetMap tiles require network access.

Leave the destination blank for discovery. Try San Francisco (SFO, OAK, SJC), Tokyo, Shanghai, Europe, a country or an IATA code. Select one way or round trip and optional exact dates, maximum USD budget and maximum stops per leg. One-way and round-trip prices are always separate. Flexible defaults omit dates. Save a search to preserve exact dates. Use the heart to save an airport, or add a region under My trips. Saved searches and favorites are clickable.

The results show one top match per destination airport. Lowest price uses USD. Fewest stops uses the maximum on either leg, shortest uses total minutes, and best overall compares price plus $50 per stop on the busiest leg plus $10 per hour. This score never changes the fare displayed. Missing ranking attributes sort last. If all rows lack required details the app falls back to price. Unknown stops fail an explicit stops filter.

## Storage and architecture

Axum and Tokio use the existing SQLx connection pool, session middleware, role checks and PostgreSQL audit triggers. Compose keeps the existing database name, user and postgres_data volume for compatibility. The four original migration files stay intact. The additive migration 202612220001 enables PostGIS and adds these tables.

- airport and city hold scheduled-service airports and municipality lookup points with a spatial GiST index on airport locations.
- flight_price_observation stores provider, airport keys, trip, dates, USD price, optional airline, duration, stops and provider time. A fingerprint deduplicates identical normalized fares. fetched_at is the first fetch and last_seen the latest retrieval. Repeated identical observations update last_seen. History is a set of distinct fares rather than a time series of every poll.
- ingestion_run records scope, status, counts and timestamps. Redis caches airport and successful discovery payloads for five minutes. cached_at on a cache hit is distinct from provider and retrieval times. PostgreSQL remains available if Redis calls fail.
- user_preferences stores the preferred airport and settings including favorite regions. saved_search stores per-user criteria with duplicate protection. Changes use the existing audit_log. Historical tables remain on disk without application routes.

The bundled [OurAirports](https://ourairports.com/data/) snapshot contains 4,009 scheduled-service airports and 31,058 municipality entries. The import upserts on startup. Refresh the snapshot with `python3 backend/airports.py` (requires curl), review the changes and rebuild. The importer does not delete existing references. Back up an existing volume before upgrades. Never use `docker compose down -v` to restart. The academic source is tagged csci5560-final-before-aviusnow.

## HTTP API

Prefix paths with /api through Nginx. Send JSON bodies and use Authorization with a Bearer token for private routes.

| Method | Path | Purpose |
|---|---|---|
| GET | /health | Database readiness |
| GET | /airports/search, /airports/nearby | q is an airport, name or municipality |
| GET | /flights/discover, /flights/search | Ranked fares for an origin |
| GET | /flights/price-history | Up to 100 distinct stored observations ordered by first fetch |
| GET, PUT | /preferences | Own home, favorites and search |
| GET, POST | /saved-searches | List or save own criteria |
| DELETE | /saved-searches/{id} | Remove own search |
| POST | /auth/login, /auth/logout, /auth/password | Account sessions and password changes |
| GET | /auth/me | Signed-in identity |
| GET, POST, PATCH | /auth/users, /auth/users/{id} | Administrator list, create and update |

Example requests

```sh
curl 'http://localhost:8080/api/airports/nearby?q=Murfreesboro%2C%20Tennessee'
curl 'http://localhost:8080/api/flights/search?origin=BNA&destination=San%20Francisco&trip=round&budget=400&priority=best'
```

Search criteria are strings. Use origin, destination, trip (round or oneway), depart and returning (YYYY-MM-DD), budget, stops (0, 1 or 2) and priority (price, nonstop, duration or best). Empty optional values remove filters. PUT /preferences accepts a home string, favorites array and search object. POST /saved-searches accepts the search object directly.

## Tests and troubleshooting

Install stable Rust with Cargo, Node 24 with npm and Python 3 for local checks. Docker must run for the disposable integration test.

```sh
cargo test --locked --manifest-path backend/Cargo.toml
python3 backend/test-stack.py
npm --prefix frontend ci
npm --prefix frontend run lint
npm --prefix frontend run build
docker compose config --quiet
```

The test runner starts isolated PostGIS and Redis containers on temporary loopback ports, disables provider access and stops those containers afterward. It exercises fresh migrations, spatial search, fare ranking, deduplication, database constraints, Redis, authentication and account data.

If startup fails, inspect `docker compose logs --tail=80 api db web`. Check port 8080, the existing database password and PostGIS availability. If a search is empty, clear dates and filters and check the source and refresh status. A rejected request may indicate missing provider access. If authentication expires, sign in again.

## Limits and plans

The app uses one provider endpoint, integer USD fares and a bounded first page. Broad regions and countries filter available observations locally. City aliases are limited and targeted requests may miss secondary airports. The map uses approximate municipality locations. Historical data is available via API only. Before wider deployment add a retention policy suited to your provider agreement, distributed rate limiting, production TLS and account provisioning. Planned features include opt-in price alerts, broader geographic aliases and emissions comparisons with a suitable data source.

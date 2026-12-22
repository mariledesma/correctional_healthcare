CREATE EXTENSION IF NOT EXISTS postgis;
CREATE TABLE airport(
 code text PRIMARY KEY CHECK(code ~ '^[A-Z]{3}$'), name text NOT NULL, icao text,
 city text NOT NULL, country text NOT NULL, iso text NOT NULL, region text NOT NULL,
 state text NOT NULL, kind text NOT NULL, lat float8 CHECK(lat BETWEEN -90 AND 90),
 lon float8 CHECK(lon BETWEEN -180 AND 180),
 location geography(Point,4326) GENERATED ALWAYS AS (ST_SetSRID(ST_MakePoint(lon,lat),4326)::geography) STORED
);
CREATE INDEX airport_geo ON airport USING gist(location);
CREATE TABLE city(city text,state text,country text,lat float8 NOT NULL,lon float8 NOT NULL,PRIMARY KEY(city,state,country));
CREATE INDEX city_lookup ON city(lower(city));
CREATE TABLE user_preferences(user_id text PRIMARY KEY REFERENCES app_user ON DELETE CASCADE,
 origin text NOT NULL REFERENCES airport, settings jsonb NOT NULL CHECK(jsonb_typeof(settings)='object'));
CREATE TABLE saved_search(id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,user_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
 origin text NOT NULL REFERENCES airport, criteria jsonb NOT NULL, UNIQUE(user_id,criteria));
CREATE TRIGGER preferences_audit AFTER INSERT OR UPDATE OR DELETE ON user_preferences FOR EACH ROW EXECUTE FUNCTION audit_changes('user_id');
CREATE TRIGGER searches_audit AFTER INSERT OR DELETE ON saved_search FOR EACH ROW EXECUTE FUNCTION audit_changes('id');
CREATE TABLE ingestion_run(id bigserial PRIMARY KEY, scope text NOT NULL, started_at timestamptz NOT NULL DEFAULT now(), finished_at timestamptz, status text NOT NULL, received int DEFAULT 0);
CREATE INDEX recent_runs ON ingestion_run(scope,started_at DESC);
CREATE TABLE flight_price_observation(
 fingerprint text PRIMARY KEY, provider text NOT NULL, origin text NOT NULL REFERENCES airport,
 destination text NOT NULL REFERENCES airport CHECK(destination<>origin),
 trip text NOT NULL CHECK(trip IN ('oneway','round')), departure date NOT NULL, "returning" date,
 CHECK((trip='round')=("returning" IS NOT NULL)), CHECK("returning">=departure),
 price bigint NOT NULL CHECK(price>0),currency text NOT NULL CHECK(currency='USD'),
 airline text, stops int CHECK(stops>=0),duration int CHECK(duration>0),
 observed_at timestamptz, fetched_at timestamptz NOT NULL DEFAULT now(), last_seen timestamptz NOT NULL DEFAULT now());
CREATE INDEX fare_lookup ON flight_price_observation(provider,origin,trip,departure,price);
CREATE INDEX fare_history ON flight_price_observation(origin,destination,fetched_at DESC);

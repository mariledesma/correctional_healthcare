import { useState, useEffect, useRef } from "react";
import { MapContainer, TileLayer, CircleMarker, Popup } from "react-leaflet";
import { request, setToken, getToken } from "./api";
import "./App.css";

const initial = {
  origin: "BNA",
  destination: "",
  trip: "round",
  depart: "",
  returning: "",
  stops: "",
  budget: "",
  priority: "price",
};
const stamp = (t) => new Date(t).toLocaleString();
const day = (d) =>
  new Date(d + "T12:00:00").toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
const trip = (q) => (q.trip === "round" ? "Round trip" : "One way");
function Fare({ f, onStar, starred }) {
  return (
    <article>
      <div className="route">
        <span>
          {f.origin} <i>✈</i> {f.destination}
        </span>
        <button
          aria-label={"Favorite " + f.city}
          aria-pressed={starred}
          onClick={onStar}
        >
          {starred ? "♥" : "♡"}
        </button>
      </div>
      <h3>{f.city}</h3>
      <small>{f.country}</small>
      <p>
        {day(f.departure)}
        {f.returning ? " – " + day(f.returning) : ""}
      </p>
      <div className="details">
        {f.airline && "Airline " + f.airline + " · "}
        {f.stops == null
          ? "Stops unknown"
          : f.stops === 0
            ? "Nonstop"
            : f.stops + " stop(s) max per leg"}{" "}
        ·{" "}
        {f.duration
          ? Math.floor(f.duration / 60) + "h " + (f.duration % 60) + "m total"
          : "Duration unknown"}
      </div>
      <div className="cost">
        <b>${f.price}</b> USD · {trip(f)}
      </div>
      <small>
        {f.provider} {f.stale && "· Older result"}
        <br />
        {f.observed_at
          ? "Last observed " + stamp(f.observed_at)
          : "Observation time unavailable"}
        <br />
        Fetched {stamp(f.last_seen)}
      </small>
    </article>
  );
}
export default function App() {
  const [q, setQ] = useState(initial),
    [home, setHome] = useState("BNA"),
    [air, setAir] = useState([]),
    [data, setData] = useState(null),
    [applied, setApplied] = useState(initial);
  const [user, setUser] = useState(null),
    [saved, setSaved] = useState([]),
    [favorites, setFavorites] = useState([]),
    [profile, setProfile] = useState(null),
    [msg, setMsg] = useState(""),
    [busy, setBusy] = useState(false);
  const dialog = useRef(),
    seq = useRef(0);
  const change = (patch) => setQ((old) => ({ ...old, ...patch }));
  const fail = (e) => setMsg(e.message);
  async function search(query) {
    const n = ++seq.current;
    setBusy(true);
    setMsg("");
    try {
      const res = await request(
        "/flights/" +
          (query.destination ? "search" : "discover") +
          "?" +
          new URLSearchParams(query),
      );
      if (n === seq.current) {
        setData(res);
        setApplied(query);
      }
    } catch (e) {
      if (n === seq.current) {
        setData(null);
        fail(e);
      }
    } finally {
      if (n === seq.current) setBusy(false);
    }
  }
  async function load() {
    const [u, p, list] = await Promise.all([
      request("/auth/me"),
      request("/preferences"),
      request("/saved-searches"),
    ]);
    setUser(u);
    setSaved(list);
    setProfile(p);
    setFavorites(p?.favorites || []);
    if (p) {
      setHome(p.home || p.search.origin);
      setQ(p.search);
      search(p.search);
    } else search(initial);
  }
  function reset() {
    setToken(null);
    setUser(null);
    setProfile(null);
    setSaved([]);
    setFavorites([]);
    setHome("BNA");
    setQ(initial);
    search(initial);
  }
  useEffect(() => {
    const start = setTimeout(() => {
      if (getToken()) load().catch(fail);
      else search(initial);
    }, 0);
    window.addEventListener("session-expired", reset);
    return () => {
      clearTimeout(start);
      window.removeEventListener("session-expired", reset);
    };
  }, []);
  useEffect(() => {
    let active = true;
    const timer = setTimeout(() => {
      if (home.trim().length < 2) {
        setAir([]);
        return;
      }
      request("/airports/nearby?q=" + encodeURIComponent(home))
        .then((rows) => {
          if (active) {
            setAir(rows);
            if (rows.length)
              setQ((old) =>
                old.origin ? old : { ...old, origin: rows[0].code },
              );
          }
        })
        .catch(fail);
    }, 300);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [home]);
  const chosen = air.find((a) => a.code === q.origin);
  function choose(code) {
    change({ origin: code });
  }
  async function login(e) {
    e.preventDefault();
    const form = e.currentTarget;
    try {
      const r = await request("/auth/login", {
        method: "POST",
        body: Object.fromEntries(new FormData(form)),
      });
      setToken(r.access_token);
      form.reset();
      dialog.current.close();
      await load();
    } catch (err) {
      fail(err);
      dialog.current.close();
    }
  }
  function account() {
    if (user) return true;
    dialog.current.showModal();
    return false;
  }
  async function persist(p) {
    if (!account()) return;
    try {
      const result = await request("/preferences", { method: "PUT", body: p });
      setProfile(result);
      setFavorites(result.favorites);
      setMsg("Preferences saved.");
    } catch (e) {
      fail(e);
    }
  }
  function star(code) {
    if (!code) return;
    const f = favorites.includes(code)
      ? favorites.filter((v) => v !== code)
      : [...favorites, code];
    persist({
      ...profile,
      home: profile?.home || home,
      search: profile?.search || { ...initial, origin: q.origin },
      favorites: f,
    });
  }
  async function modify(id) {
    if (!account()) return;
    try {
      await request(
        "/saved-searches" + (id ? "/" + id : ""),
        id ? { method: "DELETE" } : { method: "POST", body: q },
      );
      setSaved(await request("/saved-searches"));
      setMsg(id ? "Search removed." : "Search saved.");
    } catch (e) {
      fail(e);
    }
  }
  function run(next) {
    setQ(next);
    setHome(next.origin);
    search(next);
    document.getElementById("explore").scrollIntoView();
  }
  const [today] = useState(() => new Date().toISOString().slice(0, 10));
  const bind = (k) => ({
    value: q[k],
    onChange: (e) => change({ [k]: e.target.value }),
  });
  return (
    <>
      <header>
        <nav>
          <a className="brand" href="#explore">
            <span>✈</span>Avius<b>Now</b>
          </a>
          <a href="#deals">Explore</a>
          <a href="#saved">My trips</a>
          <a href="#map">Airports</a>
          <button
            onClick={() =>
              user
                ? request("/auth/logout", { method: "POST" })
                    .then(reset)
                    .catch(fail)
                : account()
            }
          >
            {user ? user.username + " · Sign out" : "Sign in"}
          </button>
        </nav>
      </header>
      <main id="explore">
        <section className="hero">
          <div className="sky" aria-hidden="true">
            <svg viewBox="0 0 540 220">
              <circle cx="392" cy="102" r="75" fill="#ffd599" />
              <path
                d="M0 195 Q110 50 220 138 T480 59"
                stroke="white"
                strokeDasharray="6 8"
                strokeWidth="2"
                fill="none"
              />
              <text
                x="450"
                y="90"
                fontSize="82"
                fill="white"
                transform="rotate(-30 450 90)"
              >
                ✈
              </text>
              <path
                d="M0 225L145 143L201 165L305 95L407 172L481 129L540 168V225"
                fill="#469798"
              />
              <path
                d="M0 224L200 179L279 205L420 157L540 195V225"
                fill="#186e76"
              />
            </svg>
          </div>
          <div className="heroText">
            <small>FLIGHT DISCOVERY</small>
            <h1>Where to next?</h1>
            <p>Find a fare that fits your plans.</p>
          </div>
        </section>
        <form
          className="search"
          onSubmit={(e) => {
            e.preventDefault();
            search(q);
          }}
        >
          <div className="tabs">
            {["round", "oneway"].map((t) => (
              <button
                key={t}
                type="button"
                aria-pressed={q.trip === t}
                onClick={() => change({ trip: t, returning: "" })}
              >
                {trip({ trip: t })}
              </button>
            ))}
          </div>
          <div className="grid">
            <label>
              Home city or airport
              <input
                value={home}
                placeholder="Murfreesboro, TN"
                onChange={(e) => {
                  setHome(e.target.value);
                  setAir([]);
                  choose("");
                }}
              />
            </label>
            <label>
              Fly from
              <select
                required
                value={q.origin}
                onChange={(e) => choose(e.target.value)}
              >
                <option value="">Choose airport</option>
                {q.origin && !chosen && <option>{q.origin}</option>}
                {air.map((a) => (
                  <option key={a.code} value={a.code}>
                    {a.code} · {a.city}{" "}
                    {a.km != null ? "(" + a.km + " km)" : ""}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Destination
              <input placeholder="Anywhere" {...bind("destination")} />
            </label>
            <label>
              Budget in USD
              <input
                type="number"
                min="1"
                placeholder="No limit"
                {...bind("budget")}
              />
            </label>
            <label>
              Depart
              <input type="date" min={today} {...bind("depart")} />
            </label>
            <label>
              Return
              <input
                type="date"
                disabled={q.trip === "oneway"}
                min={q.depart || today}
                {...bind("returning")}
              />
            </label>
            <label>
              Stops per leg
              <select {...bind("stops")}>
                <option value="">Any stops</option>
                <option value="0">Nonstop only</option>
                <option value="1">Up to 1</option>
                <option value="2">Up to 2</option>
              </select>
            </label>
            <label>
              Sort by
              <select {...bind("priority")}>
                <option value="price">Cheapest</option>
                <option value="nonstop">Fewest stops</option>
                <option value="duration">Shortest</option>
                <option value="best">Best overall</option>
              </select>
            </label>
          </div>
          <div className="actions">
            <button className="cta" disabled={busy}>
              {busy ? "Looking…" : "Explore fares →"}
            </button>
            <button type="button" disabled={!q.origin} onClick={() => modify()}>
              Save search
            </button>
            <button
              type="button"
              disabled={!q.origin}
              onClick={() =>
                persist({
                  home,
                  favorites,
                  search: { ...q, depart: "", returning: "" },
                })
              }
            >
              Set as my defaults
            </button>
          </div>
          <small>
            The closest suggested airport can be changed under Fly from. Leave
            dates blank for flexible travel. Best overall adds $50 per stop on
            the busiest leg and $10 per total hour to the ranking score. Missing
            details rank last.
          </small>
        </form>
        {msg && (
          <p className="notice" role="status">
            {msg}
          </p>
        )}
        <section id="deals">
          <div className="heading">
            <h2>
              Deals from {applied.origin}{" "}
              {applied.destination && "to " + applied.destination}
            </h2>
            <span>{trip(applied)} · USD</span>
          </div>
          {data && (
            <>
              {data.source === "Demo fixture" ? (
                <p className="notice">
                  Demo fares · Sample prices and dates for testing. No real
                  offers.
                </p>
              ) : (
                <p>
                  Recently observed fares via Aviasales / Travelpayouts. Price
                  and availability may have changed.
                </p>
              )}
              {data.status !== "ok" && (
                <p role="status">
                  Refresh {data.status.replaceAll("_", " ")}. Any results below
                  come from earlier fetches.
                </p>
              )}
              {data.cached_at && <small>Cached {stamp(data.cached_at)}</small>}
              {data.ranking !== applied.priority && (
                <p>Ranking details unavailable. Showing cheapest first.</p>
              )}
              <div className="cards">
                {data.fares.map((f) => (
                  <Fare
                    key={f.destination}
                    f={f}
                    starred={favorites.includes(f.destination)}
                    onStar={() => star(f.destination)}
                  />
                ))}
              </div>
              {!data.fares.length && (
                <p>
                  No matching fares in the available data. Try flexible dates or
                  another destination.
                </p>
              )}
            </>
          )}
        </section>
        <section id="saved">
          <h2>My trips</h2>
          {!user ? (
            <button onClick={account}>Sign in to save your preferences</button>
          ) : (
            <>
              <p>
                Home airport ·{" "}
                {profile?.search.origin || "Choose your defaults above"}
              </p>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  star(e.target.elements.place.value.trim());
                  e.target.reset();
                }}
              >
                <label>
                  Favorite city, airport, country or region
                  <input name="place" required placeholder="Europe" />
                </label>
                <button>Add or remove favorite</button>
              </form>
              {favorites.map((f) => (
                <button key={f} onClick={() => run({ ...q, destination: f })}>
                  {f}
                </button>
              ))}
              <h3>Saved searches</h3>
              {!saved.length && <p>Your saved searches will appear here.</p>}
              {saved.map(({ id, search: s }) => (
                <div key={id}>
                  <button onClick={() => run(s)}>
                    {s.origin} → {s.destination || "Anywhere"} · {trip(s)}{" "}
                    {s.depart} {s.budget && "· $" + s.budget}
                  </button>
                  <button onClick={() => modify(id)}>Remove</button>
                </div>
              ))}
            </>
          )}
        </section>
        <section id="map">
          <h2>Departure airports</h2>
          <p>Distances are approximate. Scheduled service varies by route.</p>
          {air.length > 0 ? (
            <MapContainer
              key={JSON.stringify([home, q.origin, air[0].code])}
              center={[(chosen || air[0]).lat, (chosen || air[0]).lon]}
              zoom={7}
              scrollWheelZoom={false}
            >
              <TileLayer
                url="https://tile.openstreetmap.org/{z}/{x}/{y}.png"
                attribution='© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>'
                referrerPolicy="strict-origin-when-cross-origin"
              />
              {air.map((a) => (
                <CircleMarker
                  key={a.code}
                  center={[a.lat, a.lon]}
                  radius={a.code === q.origin ? 12 : 8}
                  pathOptions={{
                    color: a.code === q.origin ? "#ec6228" : "#075869",
                    fillOpacity: 0.85,
                  }}
                >
                  <Popup>
                    {a.name} · {a.state}, {a.country}
                    <br />
                    <button
                      onClick={() => {
                        choose(a.code);
                        document.getElementById("explore").scrollIntoView();
                      }}
                    >
                      Fly from {a.code}
                    </button>
                  </Popup>
                </CircleMarker>
              ))}
            </MapContainer>
          ) : (
            <p>Enter a city or airport above to find nearby departures.</p>
          )}
        </section>
        <footer>Airport data from OurAirports · AviusNow</footer>
      </main>
      <dialog ref={dialog}>
        <form onSubmit={login}>
          <h2>Welcome back</h2>
          <label>
            Username
            <input name="username" required autoComplete="username" />
          </label>
          <label>
            Password
            <input
              type="password"
              name="password"
              required
              autoComplete="current-password"
            />
          </label>
          <button className="cta">Sign in</button>
          <button type="button" onClick={() => dialog.current.close()}>
            Cancel
          </button>
        </form>
      </dialog>
    </>
  );
}

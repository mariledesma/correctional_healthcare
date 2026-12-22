import csv, io, json, subprocess
from pathlib import Path

def rows(name):
    url = 'https://davidmegginson.github.io/ourairports-data/' + name + '.csv'
    data = subprocess.check_output(['curl','-fsSL','--retry','2',url])
    return list(csv.DictReader(io.StringIO(data.decode('utf-8-sig'))))

countries = {r['code']: r['name'] for r in rows('countries')}
regions = {r['code']: r['name'] for r in rows('regions')}
places, airports = {}, {}
for r in rows('airports'):
    city, code = r['municipality'], r['iata_code']
    if r['type'] not in ('large_airport','medium_airport','small_airport'): continue
    state = regions.get(r['iso_region'], '')
    country = countries.get(r['iso_country'], r['iso_country'])
    lat, lon = float(r['latitude_deg']), float(r['longitude_deg'])
    if city:
        places.setdefault((city,state,country), [city,state,country,lat,lon])
    if r['scheduled_service'] == 'yes' and len(code)==3 and code.isalpha() and code.isascii():
        airports[code] = dict(code=code, name=r['name'], icao=r.get('icao_code') or None,
            city=city or r['name'], country=country, iso=r['iso_country'], region=r['continent'],
            state=state, kind=r['type'], lat=lat, lon=lon)
assert len(airports)>2000 and 'BNA' in airports
Path(__file__).with_name('airports.json').write_text(json.dumps(dict(airports=list(airports.values()),
    places=[dict(city=c,state=s,country=k,lat=a,lon=b) for c,s,k,a,b in places.values()]),ensure_ascii=False,indent=1))
print(len(airports),len(places),airports['BNA'],[v for v in places.values() if v[0]=='Murfreesboro'])

"""Run integration checks against disposable loopback-only containers."""
import os, secrets, subprocess, time
from pathlib import Path

os.chdir(Path(__file__).parent)
containers = []
def start(image, port, *options):
    cid = subprocess.check_output(['docker','run','--rm','-d','-p',f'127.0.0.1::{port}',*options,image],text=True).strip()
    containers.append(cid)
    return subprocess.check_output(['docker','port',cid,str(port)],text=True).strip().split(':')[-1]

try:
    password = secrets.token_hex(24)
    db = start('postgis/postgis:17-3.5',5432,'-e','POSTGRES_PASSWORD='+password)
    cache = start('redis:7-alpine',6379)
    for _ in range(60):
        if subprocess.run(['docker','exec',containers[0],'pg_isready','-h','127.0.0.1','-U','postgres'],capture_output=True).returncode==0:
            break
        time.sleep(1)
    env = dict(os.environ, TEST_DATABASE_URL=f'postgres://postgres:{password}@127.0.0.1:{db}/postgres',
        TEST_REDIS_URL=f'redis://127.0.0.1:{cache}/', TRAVELPAYOUTS_API_TOKEN='')
    subprocess.run(['cargo','test','--locked','--test','avius','--','--ignored'],env=env,check=True)
finally:
    for cid in containers:
        subprocess.run(['docker','stop',cid],stdout=subprocess.DEVNULL)

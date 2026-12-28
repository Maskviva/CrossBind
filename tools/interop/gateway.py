import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from bridge import check_startup
from lab import ROOT, VERSIONS, output_dir, prepare, ready, start, stop
from run import expected_filters, memory, probe

GATEWAY = ROOT / 'target/release/crossbind-gateway.exe'


def read(path):
    return path.read_text(encoding='utf8', errors='replace')


def wait_for(proc, path, *expected):
    for _ in range(200):
        if proc.poll() is not None:
            raise RuntimeError((path.name, 'early exit', proc.returncode))
        text = read(path)
        if all(key in text for key in expected):
            return text
        time.sleep(.3)
    raise RuntimeError(('startup timeout', path.name))


def environment():
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith('CROSSBIND_')}
    return dict(env, CROSSBIND_SERVER_VERSION='1.26.60', CROSSBIND_TRUSTED_CIDRS='127.0.0.1/32')


def reject(path, expected, **extra):
    result = subprocess.run([GATEWAY, path], env=dict(environment(), **extra),
                            capture_output=True, timeout=6, creationflags=subprocess.CREATE_NO_WINDOW)
    if not result.returncode or expected not in result.stderr.decode('utf8', errors='replace'):
        raise RuntimeError(('gateway failed negative test', expected))


def preflight(out, port):
    path = out / 'invalid.properties'
    for value, reason in [('', 'online-mode=false'), ('online-mode=true', 'online-mode=false'),
                          ('online-mode=false\ntransport=raknet', 'NetherNet backend'),
                          (f'online-mode=false\nserver-udp-ports={port}', 'overlaps server-port')]:
        path.write_text(f'server-ip=127.0.0.1\nserver-port={port}\n{value}\n')
        reject(path, reason)
    path.write_text(f'server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\n')
    reject(path, 'NetherNet backend', CROSSBIND_SERVER_VERSION='2259')
    for value in ['', '0.0.0.0/0', '192.0.2.0/24']:
        reject(path, 'CROSSBIND_TRUSTED_CIDRS', CROSSBIND_TRUSTED_CIDRS=value)


def group(folder, port, clients, gateway, server):
    folder.mkdir()
    offset = len(read(gateway))
    host_offset = len(read(server))
    with ThreadPoolExecutor(max_workers=3) as pool:
        jobs = [pool.submit(probe, folder, port, v, 2225, 'bridge', 'raknet', pier=True,
                            participant=(f'Lab{chr(65+i)}', 6500, 5 + i)) for i, v in enumerate(clients)]
        jobs.append(pool.submit(probe, folder, port, 2225, 2225, 'native', 'nethernet', pier=True,
                                participant=('LabNative', 6500, 6)))
        rows = [j.result() for j in jobs]
    for _ in range(50):
        log = read(gateway)[offset:]
        if log.count(' closed') >= len(clients):
            break
        time.sleep(.2)
    lines = read(server)[host_offset:]
    events = re.findall(r'session (\d+) spawned (\d+) -> 2225 nethernet', log)
    keys = {int(v): int(k) for k, v in events}
    for row in rows[:-1]:
        key = keys.get(row['Client'])
        ids = re.findall(rf'session {key} filtered Clientbound packet (\d+)', log)
        row['GatewayFiltered'] = list(map(int, ids))
        expected = expected_filters(row['Client'], 2225)
        if row['Client'] < 944:
            expected.add(341)
        row['OK'] &= (key is not None and set(row['GatewayFiltered']) == expected
                      and f'session {key} closed' in log)
        (folder / f"{row['Client']}-bridge.json").write_text(json.dumps(row, indent=2))
    overlap = max(0, min(r['ConfirmedMS'] for r in rows) - max(r['SpawnedMS'] for r in rows))
    runtime_ids = {r['RuntimeID'] for r in rows if r['RuntimeID']}
    distinct = len(runtime_ids) == len(rows)
    peers = all(set(r['Peers'] or []) == runtime_ids - {r['RuntimeID']} for r in rows)
    host_init = lines.count('Inbound id=113 ')
    passed = (overlap >= 2000 and distinct and peers and host_init == len(rows) and all(r['OK'] for r in rows)
              and len(events) == len(set(keys.values())) == len(clients) and ' failed:' not in log
              and ' dropped ' not in log and lines.count('Inbound id=69 ') >= 3 * len(rows)
              and lines.count('Outbound id=70 ') >= 3 * len(rows))
    result = dict(Clients=clients, OverlapMS=overlap, DistinctIDs=distinct, HostInit=host_init,
                  PeersMatch=peers, Chunks=[r['Chunks'] for r in rows], OK=passed)
    print(result, flush=True)
    return result


def run(out, versions):
    if len(versions) % 2 or any(a == b for a,b in zip(versions[::2], versions[1::2])) or not set(versions) <= set(VERSIONS):
        raise ValueError('expected pairs of known protocols')
    ready()
    if memory() < 1.2:
        raise RuntimeError('insufficient memory')
    out.mkdir(exist_ok=False)
    dest, port = prepare(2225, True, 'nethernet', omit_transport=True)
    preflight(out, port)
    props = dest / 'server.properties'
    ll = dest / 'mods/LeviLamina/config/Config.json'
    saved = {path: path.read_bytes() for path in (props, ll)}
    host = sidecar = None
    server, gateway = out / 'server.log', out / 'gateway.log'
    groups = []
    try:
        text = read(props).replace('max-players=1\n', 'max-players=3\n').replace(f'server-udp-ports={port}\n', 'server-udp-ports=32227\n')
        if 'server-ip=127.0.0.1\n' not in text or 'server-udp-ports=32227\n' not in text or 'max-players=3\n' not in text:
            raise RuntimeError('not an isolated lab configuration')
        props.write_bytes(text.encode())
        cfg = json.loads(ll.read_text(encoding='utf-8-sig'))
        cfg['targeted']['netherNetPatch']['enable'] = False
        ll.write_text(json.dumps(cfg, indent=4), encoding='utf8')
        host = start(dest, server, pier=True)
        startup = wait_for(host, server, 'loopguard active', 'crossbind enabled')
        check_startup(startup, 'nethernet', port, True, False)
        with gateway.open('wb') as log:
            sidecar = subprocess.Popen([GATEWAY, props], env=environment(), stdout=log, stderr=subprocess.STDOUT,
                                       creationflags=subprocess.CREATE_NO_WINDOW)
        wait_for(sidecar, gateway, f'UDP port {port} bound', 'max sessions 3')
        reject(props, 'cannot bind RakNet UDP')
        for i in range(0, len(versions), 2):
            groups.append(group(out / f'group{i//2}', port, versions[i:i+2], gateway, server))
            if sidecar.poll() is not None:
                raise RuntimeError('gateway exited')
            time.sleep(1)
        if props.read_bytes() != text.encode():
            raise RuntimeError('properties changed by gateway or host')
    finally:
        try:
            if sidecar and sidecar.poll() is None:
                sidecar.terminate()
                sidecar.wait(6)
        finally:
            try:
                if host:
                    stop(host)
            finally:
                for path, data in saved.items():
                    path.write_bytes(data)
    passed = 'crossbind disabled' in read(server) and all(g['OK'] for g in groups)
    result = dict(ServerPort=port, NetherNetUDP=32227, TransportOmitted=True, Groups=groups, OK=passed)
    (out / 'summary.json').write_text(json.dumps(result, indent=2))
    return passed


if __name__ == '__main__':
    sys.exit(int(not run(output_dir(sys.argv[1]), list(map(int, sys.argv[2:])) or [859, 2259, 860, 2225, 898, 2193, 924, 2169, 944, 2168, 975, 1001])))

import ctypes
import json
import re
import subprocess
import sys
import time
import traceback
from lab import LAB, ROOT, VERSIONS, output_dir, prepare, start, stop, transport

ORDER = sorted(VERSIONS)
LIVE = ROOT / 'target/release/examples/live.exe'


def memory():
    m = (ctypes.c_uint64 * 8)()
    m[0] = 64
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m)):
        raise OSError('memory status')
    return round(m[2] / 2**30, 2)


def expected_filters(client, server):
    return {packet for packet, first in ((337, 924), (338, 924), (344, 944)) if client < first <= server}


def probe(folder, port, client, server, mode, network, *, pier=False, participant=None):
    variant = '-bridge' if mode == 'bridge' and client < 2168 else ''
    if participant:
        variant = '-gateway'
    cmd = [LAB / f'probe{client}{variant}.exe', str(server), str(port), network, mode, LIVE]
    if participant:
        cmd.extend(map(str, participant))
    r = subprocess.run(cmd, capture_output=True, timeout=50, creationflags=subprocess.CREATE_NO_WINDOW)
    errors = r.stderr.decode('utf8', errors='replace').splitlines()
    errors = [re.sub(r'(decode packet \*packet\.\w+:).*', r'\1 invalid payload', x)
              for x in errors if x.startswith(('packet ', 'radius ', 'drop ', 'filtered ', 'unknown ', 'reason ', 'Clientbound ', 'Serverbound ')) or 'decode packet' in x]
    log = '\n'.join(x.split('0x')[0][:420] for x in errors[:60])
    (folder / f'{client}-{mode}.log').write_text(log, encoding='utf8')
    if r.returncode != 0:
        raise ValueError(f'client exit {r.returncode}: {log[:200]}')
    row = json.loads(r.stdout)
    if (row['Client'], row['Server'], row['Mode'], row['Network']) != (client, server, mode, network):
        raise ValueError('unexpected probe result')
    row['Port'] = port
    if variant and client < 2168:
        row['TransportDependency'] = 'tools/transport/go.mod'
    if row['Error']:
        stage = row['Error'].partition(':')[0]
        row['Error'] = stage if stage in ('login','spawn','world','world confirmation timeout') else 'probe error'
    row['DisconnectReasons'] = [int(x.split()[1]) for x in errors if re.fullmatch(r'reason [0-9]+', x)]
    row['UnknownIDs'] = [int(x.split()[1]) for x in errors if re.fullmatch(r'unknown [0-9]+', x)]
    unknown_ok = row['Unknown'] == len(row['UnknownIDs']) and (not row['UnknownIDs'] or (pier and row['UnknownIDs'] == [201]))
    row['FilteredIDs'] = [int(x.split()[2]) for x in errors if re.fullmatch(r'filtered Clientbound [0-9]+', x)]
    row['Filtered'] = len(row['FilteredIDs'])
    expected = expected_filters(client, server)
    filtered_ok = set(row['FilteredIDs']) <= expected and all(errors.count(f'drop false {i}') == row['FilteredIDs'].count(i) for i in expected)
    row['RegistryOK'] = (row.get('ActorEntries', 0) > 0 and row.get('InvalidItemRefs') == 0
                         and not any(row[k] for k in ('DuplicateItems', 'MissingBlockItems', 'BadRegistry')))
    row['OK'] = (row['RegistryOK'] and all(row[k] for k in ('Settings','Login','Start','Spawn','Init','Items','Chunks'))
                 and row['Roundtrips'] == 2 and row['Dropped'] == row['Filtered'] and not row['Error']
                 and unknown_ok and filtered_ok and not any('decode packet' in line or 'failed to translate' in line for line in errors)
                 and (mode != 'library' or row['Rewrites'] >= 2))
    if mode != 'bridge':
        (folder / f'{client}-{mode}.json').write_text(json.dumps(row, indent=2))
        print(row, flush=True)
    return row


def run(out, server, client=None, pier=False, baseline=True):
    folder = out / (('pier' if pier else 'bds') + str(server))
    folder.mkdir(exist_ok=True, parents=True)
    print('start', folder, 'memory GiB', memory(), flush=True)
    for _ in range(60):
        if memory() >= 1.1:
            break
        time.sleep(1)
    else:
        raise RuntimeError('insufficient RAM')
    dest, port = prepare(server, pier)
    network = transport(dest, server)
    log = folder / 'server.log'
    rows = []
    proc = start(dest, log, pier)
    try:
        for _ in range(220):
            if proc.poll() is not None:
                raise RuntimeError(('server exited', proc.returncode))
            text = log.read_text(encoding='utf8', errors='replace')
            if pier:
                ok = 'crossbind enabled' in text and 'loopguard active' in text
            elif server == 2259:
                ok = 'Server started' in text and '127.0.0.1' in text
            else:
                ok = 'Local logins only' in text
            if ok:
                break
            time.sleep(.3)
        else:
            raise RuntimeError('server not ready')
        time.sleep(.6)
        if baseline:
            rows.append(probe(folder, port, server, server, 'native', network, pier=pier))
            if not rows[-1]['OK']:
                raise RuntimeError('native baseline failed')
            if client is not None:
                for _ in range(30):
                    text = log.read_text(encoding='utf8', errors='replace')
                    if 'Player disconnected:' in text or 'left the game' in text:
                        break
                    time.sleep(.3)
                time.sleep(.5)
        if client is not None:
            rows.append(probe(folder, port, client, server, 'pier' if pier else 'library', network, pier=pier))
            time.sleep(.7)
    finally:
        stop(proc)
    if pier and 'crossbind disabled' not in log.read_text(encoding='utf8', errors='replace'):
        raise RuntimeError('missing Pier shutdown')
    return rows


def plan(way, subset):
    if way == 'pier' and not subset:
        return [(2225, None, True, True)]
    if way not in ('forward', 'reverse'):
        raise ValueError(way)
    order = ORDER if way == 'forward' else ORDER[::-1]
    cases = [(server, client, pier, way == 'forward' or server == ORDER[0] or pier)
             for client, server in zip(order, order[1:]) if not subset or server in subset
             for pier in ([False, True] if server == 2225 else [False])]
    if not cases or set(subset).difference(s for s, *_ in cases):
        raise ValueError('unmatched server selection')
    return cases


def matrix(out, way, subset):
    cases = plan(way, subset)
    folder = out if way == 'pier' else out / way
    folder.mkdir(parents=True, exist_ok=False)
    results, errors = [], []
    for server, client, pier, baseline in cases:
        kind = 'pier' if pier else 'library'
        expected = [(server, server, 'native')] if baseline else []
        if client is not None:
            expected.append((client, server, kind))
        try:
            rows = run(folder, server, client, pier, baseline)
            if [(r['Client'], r['Server'], r['Mode']) for r in rows] != expected:
                raise RuntimeError('incomplete probe results')
            if baseline and not rows[0]['OK']:
                raise RuntimeError('invalid baseline')
            for r in rows:
                results.append(dict(Host='pier' if pier else 'bds', **{k: r[k] for k in
                    ('Client', 'Server', 'Mode', 'Network', 'OK', 'Chunks', 'DisconnectReasons')}))
        except Exception as exc:
            errors.append(dict(Server=server, Client=client, Mode=kind, Error=type(exc).__name__))
            traceback.print_exc()
    status = 2 if errors else int(not all(r['OK'] for r in results))
    summary = dict(Direction=way, Exit=status, Results=results, Errors=errors)
    (folder / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf8')
    for mode in ('native', 'library', 'pier'):
        group = [r for r in results if r['Mode'] == mode]
        if group:
            print(way, mode, f"{sum(r['OK'] for r in group)}/{len(group)}", flush=True)
    print(way, 'infrastructure errors:', len(errors), flush=True)
    return status


if __name__ == '__main__':
    status = 0
    try:
        out = output_dir(sys.argv[1])
        subset = set(map(int, sys.argv[3:]))
        for way in sys.argv[2].split(','):
            status = max(status, matrix(out, way, subset))
    except Exception:
        traceback.print_exc()
        status = 2
    sys.exit(status)

import argparse
import hashlib
import json
import re
import time
from concurrent.futures import ThreadPoolExecutor
from bridge import check_startup
from gateway import read, wait_for
from lab import LAB, ROOT, output_dir, prepare, ready, start, stop
from run import memory, probe

CLIENTS = [2193, 2259, 2225]


def connect(folder, port, protocol, *, online=False, group=False):
    mode = 'settings' if online else 'native'
    row = probe(folder, port, protocol, 2225, mode, 'nethernet', pier=True,
                participant=(f'Lab{protocol}', 7000 if group else 0, 6))
    if row['Rewrites'] or row['Dropped'] or online and row['SentLogin']:
        raise RuntimeError('unexpected probe interference or login')
    ok = row['SettingsBytes'] == (11 if protocol == 2259 else 10)
    if online:
        ok &= row['Up'] == 1 and not row['PlayStatus']
    else:
        ok &= row['OK'] and row['SentLogin'] and row['PlayStatus'] == [0, 3]
    row['Passed'] = ok
    return row


def addon_check(rows):
    fields = ('Packs', 'PackChunks', 'AddonItems', 'AddonComponents', 'AddonBlocks', 'AddonActors', 'AddonCreative')
    ref = next(row for row in rows if row['Client'] == 2225)
    counts = {key: ref[key] for key in fields}
    ok = all(counts.values()) and ref['WorldChecksum'] != 0
    for row in rows:
        ok &= row['RegistryOK'] and all(row[k] == ref[k] for k in fields)
        ok &= row['Client'] == 2225 or row['WorldChecksum'] == 0
    return dict(**counts, OK=ok)


def test(out, port, log, baseline, online, addons=False):
    solo = out / 'solo'
    solo.mkdir()
    rows = []
    samples = []
    for version in CLIENTS:
        row = connect(solo, port, version, online=online)
        samples.append(row)
        if baseline and version != 2225:
            row['Passed'] = (row['PlayStatus'] == [1 if version == 2193 else 2]
                             and not row['Settings'] and not row['SentLogin'])
        rows.append({k: row[k] for k in ('Client', 'SettingsBytes', 'SentLogin', 'PlayStatus', 'Items',
                                         'Chunks', 'Roundtrips', 'DisconnectReasons', 'Passed')})
        time.sleep(1)
    result = dict(OnlineMode=online, Baseline=baseline, ServerPort=port, Solo=rows,
                  OK=all(r['Passed'] for r in rows))
    if addons:
        result['Addons'] = addon_check(samples)
        result['OK'] &= result['Addons']['OK']
    if baseline or online or not result['OK']:
        return result
    concurrent = out / 'concurrent'
    concurrent.mkdir()
    offset = len(read(log))
    with ThreadPoolExecutor(max_workers=3) as pool:
        futures = [pool.submit(connect, concurrent, port, v, group=True) for v in CLIENTS]
        group = [job.result() for job in futures]
    if addons:
        result['GroupAddons'] = addon_check(group)
        result['OK'] &= result['GroupAddons']['OK'] and result['Addons'] == result['GroupAddons']
    ids = {r['RuntimeID'] for r in group if r['RuntimeID']}
    overlap = max(0, min(r['ConfirmedMS'] for r in group) - max(r['SpawnedMS'] for r in group))
    others = len(ids) == 3 and all(set(r['Peers'] or []) == ids - {r['RuntimeID']} for r in group)
    lines = read(log)[offset:]
    init = lines.count('Inbound id=113 ')
    result.update(OverlapMS=overlap, PeersMatch=others, HostInit=init, GroupChunks=[r['Chunks'] for r in group])
    result['OK'] &= (all(r['Passed'] for r in group) and overlap >= 2000 and others and init == 3
                     and min(lines.count('Inbound id=69 '), lines.count('Outbound id=70 ')) >= 9)
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def addon_world(root):
    world = root / 'worlds/CrossBindAddonData'
    if not world.resolve().is_relative_to(root.resolve()):
        raise ValueError('not a private lab world')
    for kind in ('behavior', 'resource'):
        packs = world / f'{kind}_packs'
        if not (world / f'world_{kind}_packs.json').is_file() or not packs.is_dir():
            raise ValueError('missing lab pack fixture')
        for path in packs.rglob('*'):
            if not path.resolve().is_relative_to(world.resolve()):
                raise ValueError('external pack path')
            if path.name.lower() == 'manifest.json':
                data = json.loads(path.read_text(encoding='utf-8-sig'))
                if any(mod['type'] not in ('resources', 'data') for mod in data['modules']):
                    raise ValueError('expected data and resources only')
    return world.name


def run(out, baseline, online, loader, addons=False):
    ready()
    if memory() < 1.2:
        raise RuntimeError('insufficient memory')
    out.mkdir(exist_ok=False)
    root = LAB / 'pier2225'
    props = root / 'server.properties'
    ll = root / 'mods/LeviLamina/config/Config.json'
    saved = {p: p.read_bytes() for p in (ll, props)}
    extra = {root / 'bedrock_runtime_data', root / 'mods/LeviLamina/LeviLamina.dll',
             root / 'mods/LeviLamina/manifest.json'}
    if loader != '26.60.12':
        for p in extra:
            if p.stat().st_nlink != 1 or not p.resolve().is_relative_to(root.resolve()):
                raise RuntimeError('expected private lab files')
            saved[p] = p.read_bytes()
    log = out / 'server.log'
    host = None
    try:
        dest, port = prepare(2225, True, 'nethernet', omit_transport=True)
        if loader != '26.60.12':
            for path in extra:
                path.write_bytes((LAB / 'll' / loader / path.name).read_bytes())
        packages = {name: digest(dest / 'mods/crossbind' / name) for name in ['crossbind.dll', 'crossbind-net.dll']}
        if any(digest(ROOT / 'target/crossbind-dist/server' / name) != sha for name, sha in packages.items()):
            raise RuntimeError('stale lab package')
        text = read(props).replace('max-players=1\n', 'max-players=3\n')
        text = text.replace(f'server-udp-ports={port}\n', f'server-udp-ports=127.0.0.1:{port}:{port}\n')
        if online:
            text = text.replace('online-mode=false\n', 'online-mode=true\n')
        expected = ['server-ip=127.0.0.1', f'server-udp-ports=127.0.0.1:{port}:{port}', f'server-port={port}',
                    f'online-mode={str(online).lower()}', 'max-players=3']
        if addons:
            name = addon_world(root)
            text = text.replace('level-name=CrossBindInterop\n', f'level-name={name}\n')
            expected.append(f'level-name={name}')
        if (dest != root or not set(expected) <= set(text.splitlines())
                or re.search(r'^\s*transport\s*=', text, re.M)):
            raise RuntimeError('unexpected lab configuration')
        props.write_bytes(text.encode())
        cfg = json.loads(ll.read_text(encoding='utf-8-sig'))
        cfg['targeted']['netherNetPatch']['enable'] = False
        ll.write_text(json.dumps(cfg, indent=4), encoding='utf8')
        host = start(dest, log, pier=True, native=not baseline)
        startup = wait_for(host, log, 'loopguard active', 'crossbind enabled')
        check_startup(startup, 'nethernet', port, True, False)
        if f'LeviLamina-{loader}' not in startup or f'"online-mode":"{str(online).lower()}"' not in startup:
            raise RuntimeError('unexpected BDS loader or authentication mode')
        if ('native negotiation active' in startup) == baseline:
            raise RuntimeError('unexpected handshake adapter state')
        time.sleep(1)
        result = test(out, port, log, baseline, online, addons)
        result.update(Loader=loader, Transport='nethernet', SHA256=packages)
        if props.read_bytes() != text.encode():
            raise RuntimeError('host changed server.properties')
    finally:
        try:
            if host:
                stop(host)
        finally:
            for path, data in saved.items():
                path.write_bytes(data)
    text = read(log)
    runs = 0 if baseline else 1 if online else 2
    for v in (2193, 2259):
        result['OK'] &= text.count(f'native {v} -> 2225: RequestNetworkSettings version translated') == runs
        result['OK'] &= text.count(f'native {v} -> 2225: Login version translated') == (0 if online else runs)
        result['OK'] &= text.count(f'native {v}: StartGame translated') == (0 if online else runs)
        if not baseline and not online:
            for stage in ('outbound ItemRegistry', 'outbound AvailableActorIdentifiers',
                          'received RequestChunkRadius', 'received SetLocalPlayerAsInitialized'):
                result['OK'] &= text.count(f'native {v}: {stage}') == runs
    if baseline:
        result['OK'] &= all(f'BDS PlayStatus={n}:' in text for n in (1, 2))
    result['OK'] &= ('crossbind disabled' in text and 'failed to translate' not in text
                     and 'local test bridge ready' not in text)
    (out / 'summary.json').write_text(json.dumps(result, indent=2))
    print(result, flush=True)
    return result['OK']


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('batch')
    parser.add_argument('--baseline', action='store_true')
    parser.add_argument('--online-settings', action='store_true')
    parser.add_argument('--loader', choices=['26.60.12', '26.60.14'], default='26.60.12')
    parser.add_argument('--addons', action='store_true')
    args = parser.parse_args()
    if args.addons and (args.online_settings or args.baseline):
        parser.error('--addons requires an offline full login')
    raise SystemExit(int(not run(output_dir(args.batch), args.baseline, args.online_settings, args.loader, args.addons)))

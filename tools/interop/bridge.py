import json
import re
import sys
import time
import traceback
from lab import VERSIONS, output_dir, prepare, start, stop, transport
from run import expected_filters, memory, probe


def check_host(text, backend, clients):
    if 'crossbind disabled' not in text:
        raise RuntimeError('missing Pier shutdown')
    events = re.findall(r'CrossBind bridge spawned (\d+) -> 2225 (\w+)', text)
    return (events == [(str(v), backend) for v in clients]
            and not any(key in text for key in ('local bridge dropped', 'CrossBind bridge:', 'local bridge stopped')))


def check_startup(text, backend, port, omitted, bridge):
    source = 'inferred; key absent' if omitted else 'configured'
    if f'transport={backend} ({source}), server-port={port}' not in text:
        raise RuntimeError('wrong transport, configuration source or port')
    routes = [line for line in text.splitlines() if 'available translation routes' in line]
    if len(routes) != 1 or list(map(int, re.findall(r'protocol (\d+)', routes[0]))) != [2225, *sorted(set(VERSIONS) - {2225})]:
        raise RuntimeError('missing default translation routes')
    if any(key in text for key in ('experimental routes enabled', 'preserving native handshake')):
        raise RuntimeError('unexpected route policy')
    if backend != 'nethernet':
        raise ValueError('bridge requires a NetherNet backend')
    frontend = 'raknet'
    expected = f'local test bridge ready: {frontend} 127.0.0.1:{port} -> {backend} 127.0.0.1:{port}; shared server-port'
    if bridge and expected not in text:
        raise RuntimeError('bridge not ready')
    if not bridge and ('local transport bridge off' not in text or 'local test bridge ready' in text):
        raise RuntimeError('expected native transport only')
    return frontend


def test(out, mode, clients):
    server = 2225
    omitted = mode in ('default', 'native-default')
    bridge = mode != 'native-default'
    network = 'nethernet' if omitted else mode
    if network != 'nethernet':
        raise ValueError('only RakNet -> NetherNet is supported')
    allowed = sorted(VERSIONS)
    if not bridge and clients:
        raise ValueError('native-default does not accept bridge clients')
    if bridge:
        clients = clients or allowed
    if (bridge and not clients) or len(set(clients)) != len(clients) or set(clients).difference(allowed):
        raise ValueError('invalid protocol selection for this transport')
    folder = out / mode
    folder.mkdir(parents=True, exist_ok=False)
    for _ in range(45):
        if memory() >= 1.1:
            break
        time.sleep(1)
    else:
        raise RuntimeError('insufficient RAM')
    dest, port = prepare(server, True, network, omit_transport=omitted)
    props = dest / 'server.properties'
    config = props.read_bytes()
    raw = config.decode('utf-8-sig')
    if omitted and re.search(r'^\s*transport\s*=', raw, re.M):
        raise RuntimeError('transport key still present')
    ports = re.findall(r'^server-port=(\d+)\s*$', raw, re.M)
    if ports != [str(port)]:
        raise RuntimeError('server-port mismatch')
    ll_config = dest / 'mods/LeviLamina/config/Config.json'
    original = proc = None
    results = []
    try:
        if ll_config.exists() and network == 'nethernet':
            original = ll_config.read_bytes()
            cfg = json.loads(ll_config.read_text(encoding='utf-8-sig'))
            cfg['targeted']['netherNetPatch']['enable'] = False
            ll_config.write_text(json.dumps(cfg, indent=4), encoding='utf8')
        backend = transport(dest, server)
        log = folder / 'server.log'
        proc = start(dest, log, pier=True, bridge=bridge)
        def read():
            return log.read_text(encoding='utf8', errors='replace')
        for _ in range(180):
            text = read()
            if 'loopguard active' in text and 'crossbind enabled' in text:
                break
            if proc.poll() is not None:
                raise RuntimeError(('server exited', proc.returncode))
            time.sleep(.3)
        else:
            raise RuntimeError('not ready')
        frontend = check_startup(text, backend, port, omitted, bridge)
        time.sleep(1)
        baseline = probe(folder, port, server, server, 'native', backend, pier=True)
        if not baseline['OK']:
            raise RuntimeError('native baseline failed')
        time.sleep(2)
        for client in clients:
            offset = len(read())
            result = probe(folder, port, client, server, 'bridge', frontend, pier=True)
            time.sleep(1)
            lines = read()[offset:]
            filtered = [int(i) for i in re.findall(r'local bridge filtered Clientbound packet (\d+)', lines)]
            result.update(Backend=backend, HostFiltered=len(filtered), HostFilteredIDs=filtered,
                          HostInit=lines.count('Inbound id=113 '),
                          HostRadii=lines.count('Inbound id=69 '), HostReplies=lines.count('Outbound id=70 '))
            result['OK'] &= (result['HostInit'] == 1 and min(result['HostRadii'], result['HostReplies']) >= 3
                             and set(filtered) == expected_filters(client, server)
                             and len(filtered) == lines.count('local bridge filtered')
                             and set(result['UnknownIDs']) <= set(baseline['UnknownIDs'])
                             and 'local bridge dropped' not in lines and 'CrossBind bridge:' not in lines
                             and 'local bridge stopped' not in lines)
            results.append({k: result[k] for k in ('Client', 'Server', 'Network', 'Backend', 'Port', 'OK', 'Chunks',
                                                    'HostFilteredIDs', 'UnknownIDs', 'DisconnectReasons')})
            (folder / f'{client}-bridge.json').write_text(json.dumps(result, indent=2))
            print(frontend, '->', backend, 'port', port, client, result['OK'], flush=True)
        time.sleep(1)
        post = folder / 'post'
        post.mkdir()
        after = probe(post, port, server, server, 'native', backend, pier=True)
        if not after['OK']:
            raise RuntimeError('native transport failed after bridge')
    finally:
        try:
            if proc is not None:
                stop(proc)
        finally:
            if original is not None:
                ll_config.write_bytes(original)
                if ll_config.read_bytes() != original:
                    raise RuntimeError('configuration restore failed')
    if props.read_bytes() != config:
        raise RuntimeError('server.properties changed during test')
    if [r['Client'] for r in results] != clients:
        raise RuntimeError('incomplete bridge results')
    host_ok = check_host(read(), backend, clients)
    passed = host_ok and all(r['OK'] for r in results)
    summary = dict(HostOK=host_ok, ServerPort=port, Backend=backend, TransportOmitted=omitted, Bridge=bridge,
                   NativeChunks=[baseline['Chunks'], after['Chunks']],
                   Results=results, Exit=int(not passed))
    (folder / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf8')
    return passed


if __name__ == '__main__':
    status = 0
    try:
        out = output_dir(sys.argv[1])
        for network in sys.argv[2].split(','):
            passed = test(out, network, list(map(int, sys.argv[3:])))
            status = max(status, int(not passed))
    except Exception:
        traceback.print_exc()
        status = 2
    sys.exit(status)

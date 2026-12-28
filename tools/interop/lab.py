import json
import os
import re
import shutil
import subprocess
import zipfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / 'target/interop-lab'
BDS = ROOT / 'bds server'
BUNDLES = json.loads((BDS / 'joincapture-plugin/dist/verified-bundles.json').read_text())['bundles']
VERSIONS = {r['protocol_version']: r['directory'] for r in BUNDLES}
BUILDS = {r['protocol_version']: r['bds_version'] for r in BUNDLES}
VERSIONS[2259] = '1.26.70'


def ready():
    if min(shutil.disk_usage(d).free for d in ('C:/', LAB)) < 12 * 2**30:
        raise RuntimeError('insufficient free space')


def output_dir(name):
    out = (LAB / name).resolve()
    if not re.fullmatch(r'[A-Za-z0-9_-]+', name) or out.parent != LAB.resolve():
        raise ValueError('expected a lab batch name')
    return out


def transport(dest, v):
    values = []
    for line in (dest / 'server.properties').read_text(encoding='utf-8-sig').splitlines():
        key, _, value = line.partition('=')
        if key.strip() == 'transport':
            values.append(value.strip())
    if not values:
        if v == 2193 and BUILDS.get(v) == '1.26.51.1':
            return 'raknet'
        return 'nethernet' if v >= 2193 else 'raknet'
    if len(values) != 1 or values[0] not in ('raknet', 'nethernet'):
        raise ValueError('invalid transport configuration')
    return 'nethernet' if v > 2225 else values[0]


def prepare(v, pier=False, network=None, *, omit_transport=False):
    ready()
    if omit_transport and (not pier or v != 2225 or network != 'nethernet'):
        raise ValueError('missing-key test requires the 2225 NetherNet lab')
    source = BDS / VERSIONS[v] / 'bedrock_server'
    dest = LAB / ('pier2225' if pier else f'bds{v}')
    dest.mkdir(exist_ok=True)
    if dest.resolve().parent != LAB.resolve():
        raise RuntimeError('not in lab')
    for name in ('bedrock_server.exe', 'version.txt', 'profanity_filter.wlist', 'packetlimitconfig.json',
                 'crashpad_handler.exe', 'crashpad_wer.dll'):
        if pier and name == 'bedrock_server.exe' and (dest / 'bedrock_server_mod.exe').exists():
            continue
        if (source / name).is_file() and not (dest / name).exists():
            if pier or name != 'bedrock_server.exe':
                shutil.copy2(source / name, dest / name)
            else:
                (dest / name).hardlink_to(source / name)
    for name in ('behavior_packs', 'resource_packs', 'definitions', 'config', 'data'):
        if not (source / name).exists() or (dest / name).exists():
            continue
        copy = shutil.copy2 if name in ('config', 'data') else os.link
        shutil.copytree(source / name, dest / name, copy_function=copy)
    text = (source / 'server.properties').read_text(encoding='utf8')
    port = (32226 if network == 'raknet' else 32225) if pier else 27000 + v
    opts = {'server-name': 'CrossBind test', 'server-port': port, 'enable-lan-visibility': 'false',
            'max-players': 1, 'view-distance': 8, 'tick-distance': 4, 'max-threads': 2,
            'level-name': 'CrossBindInterop', 'level-seed': '631729', 'online-mode': 'false',
            'allow-list': 'false', 'allow-cheats': 'false'}
    if v == 2259:
        opts.update({'server-ip': '127.0.0.1', 'server-public-ip': '127.0.0.1', 'server-udp-ports': port})
    else:
        opts['server-portv6'] = port + 1000
        if omit_transport:
            text = re.sub(r'^[ \t]*transport[ \t]*=.*(?:\n|$)', '', text, flags=re.M)
        elif re.search('^transport=', text, re.M):
            opts['transport'] = network or 'raknet'
        if network == 'nethernet':
            opts.update({'server-ip': '127.0.0.1', 'server-udp-ports': port})
    for key, value in opts.items():
        text, n = re.subn(rf'^(?:# )?{key}=.*$', f'{key}={value}', text, flags=re.M)
        if n != 1:
            raise ValueError((v, key, n))
    (dest / 'server.properties').write_text(text, encoding='utf8')
    if network and transport(dest, v) != network:
        raise ValueError('unsupported transport')
    (dest / 'allowlist.json').write_text('[{"name":"CBLab","ignoresPlayerLimit":false}]')
    if pier:
        if v != 2225:
            raise ValueError('Pier requires 2225')
        install_pier(dest)
    return dest, port


def install_pier(dest):
    ll = LAB / 'll'
    mods = dest / 'mods'
    mods.mkdir(exist_ok=True)
    for src in ('PeEditor/PeEditor.exe', 'PreLoader/bin/PreLoader.dll', 'bedrock-runtime-data/bedrock_runtime_data'):
        if not (dest / Path(src).name).exists():
            shutil.copy2(ll / src, dest)
    for src, name in [(ll / 'LeviLamina/LeviLamina', 'LeviLamina'), (next((ll / 'loc').glob('*/lang')), 'LeviLamina/lang'),
                      (LAB / 'api-pier-server-windows-x64/Pier', 'Pier'),
                      (ROOT / 'target/crossbind-dist/server', 'crossbind')]:
        shutil.copytree(src, mods / name, dirs_exist_ok=True, ignore=shutil.ignore_patterns('*.pdb'))
    shutil.copy2(ll / 'CrashLogger/CrashLogger.exe', mods / 'LeviLamina')
    if not (dest / 'bedrock_server_mod.exe').exists():
        if (dest / 'bedrock_server.exe').stat().st_nlink != 1:
            raise RuntimeError('server must be a private copy')
        subprocess.run([dest / 'PeEditor.exe', '-mb'], cwd=dest, check=True, timeout=40,
                       creationflags=subprocess.CREATE_NO_WINDOW)


def start(dest, log, pier=False, bridge=False, *, native=True):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith('CROSSBIND_')}
    env.pop('CB_LAB_ADDRS', None)
    if not native:
        env['CROSSBIND_NATIVE_NEGOTIATION'] = '0'
    if bridge:
        env['CROSSBIND_LOCAL_BRIDGE'] = '1'
    if pier and transport(dest, 2225) == 'nethernet':
        ips = subprocess.check_output(['powershell.exe', '-NoProfile', '-Command',
                '(Get-NetIPAddress -AddressState Preferred).IPAddress'], text=True,
                creationflags=subprocess.CREATE_NO_WINDOW).splitlines()
        env['CB_LAB_ADDRS'] = ','.join(ips)
    cwd = dest
    if pier:
        if not (dest / 'mods/loopguard/loopguard.dll').exists():
            raise ValueError('missing loopguard')
        cmd = [dest / 'bedrock_server_mod.exe']
    elif dest.name == 'bds2259':
        cmd = [dest / 'bedrock_server.exe']
    else:
        v = int(dest.name[3:])
        cwd = BDS / VERSIONS[v]
        py = cwd / '.venv/Scripts/python.exe'
        if not py.exists():
            py = cwd / 'bin/python/python.exe'
        if v == 1001:
            py = ROOT / 'target/capture-lab/py1001/Scripts/python.exe'
        plugins = dest / 'plugins'
        plugins.mkdir(exist_ok=True)
        (plugins / 'labnames.json').write_text('["CBLab"]')
        guard = ROOT / 'target/capture-lab/guard/dist/endstone_labguard-0.1.0-py3-none-any.whl'
        cmd = [py, '-m', 'endstone', '-s', dest]
        if v >= 924:
            shutil.copy2(guard, plugins)
            cmd.append('--no-interactive')
        else:
            env.update(PIP_NO_INDEX='1', PIP_RETRIES='0', PIP_DISABLE_PIP_VERSION_CHECK='1',
                       PIP_CONFIG_FILE=os.devnull, PIP_NO_CACHE_DIR='1', PIP_TIMEOUT='3')
            cache = dest / 'wheel-cache'
            with zipfile.ZipFile(guard) as z:
                z.extractall(cache)
            env['PYTHONPATH'] = str(cache)
    with log.open('wb') as out:
        return subprocess.Popen(cmd, cwd=cwd, stdin=subprocess.PIPE, stdout=out, stderr=subprocess.STDOUT,
                                creationflags=subprocess.CREATE_NO_WINDOW, env=env)


def stop(server):
    if server.poll() is not None:
        raise RuntimeError(f'server exited before stop: {server.returncode}')
    try:
        server.stdin.write(b'stop\r\n')
        server.stdin.flush()
        server.wait(timeout=30)
    except (OSError, subprocess.TimeoutExpired):
        if server.poll() is None:
            server.terminate()
        server.wait(timeout=10)
        raise
    print('server exit', server.returncode, flush=True)
    if server.returncode != 0:
        raise RuntimeError(f'unclean server exit: {server.returncode}')

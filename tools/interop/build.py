import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path
from lab import LAB, ROOT, VERSIONS, ready

CACHE = Path(subprocess.check_output(['go', 'env', 'GOMODCACHE'], text=True).strip())
PKG = 'github.com/sandertv/gophertunnel'


def bridge_probe(v):
    ready()
    src = LAB / f'go{v}'
    transport = ROOT / 'tools/transport'
    dep = r'github.com/sandertv/go-raknet v\S+'
    version = re.search(dep, (transport / 'go.mod').read_text())[0]
    mod, n = re.subn(dep, version, (src / 'go.mod').read_text())
    if n != 1:
        raise RuntimeError('missing RakNet dependency')
    (src / 'bridge.mod').write_text(mod)
    (src / 'bridge.sum').write_bytes((src / 'go.sum').read_bytes() + b'\n' + (transport / 'go.sum').read_bytes())
    exe = LAB / f'probe{v}-bridge.exe'
    subprocess.run(['go', 'build', '-p', '2', '-mod=readonly', '-modfile=bridge.mod', '-overlay=overlay.json', '-o', exe, '.'],
                   cwd=src, check=True, env=dict(os.environ, GOPROXY='off', GOWORK='off'))
    if int(subprocess.check_output([exe])) != v:
        raise ValueError('bridge client protocol mismatch')
    print('built', v, version, flush=True)


def gateway_probe(v):
    ready()
    src = LAB / f'go{v}'
    overlay = json.loads((src / 'overlay.json').read_text())
    overlay['Replace'][str(src / 'client.go')] = str(Path(__file__).resolve().with_name('client.go'))
    (src / 'gateway.json').write_text(json.dumps(overlay))
    exe = LAB / f'probe{v}-gateway.exe'
    options = ['-modfile=bridge.mod'] if v < 2168 else []
    subprocess.run(['go', 'build', '-p', '2', '-mod=readonly', *options, '-overlay=gateway.json', '-o', exe, '.'],
                   cwd=src, check=True, env=dict(os.environ, GOPROXY='off', GOWORK='off'))
    if int(subprocess.check_output([exe])) != v:
        raise ValueError('gateway client protocol mismatch')
    print('built gateway probe', v, flush=True)


def build(v):
    ready()
    source = ROOT / 'target/capture-lab' / ('probe' if v == 2259 else f'go{v}')
    work = LAB / f'go{v}'
    work.mkdir(exist_ok=True)
    for name in ['go.mod', 'go.sum']:
        shutil.copy2(source / name, work)
    version = re.search(PKG + r' (v[\d.]+)', (work / 'go.mod').read_text())[1]
    local = work / 'gt'
    if not local.exists():
        shutil.copytree(CACHE / f'{PKG}@{version}', local, copy_function=shutil.copyfile)
    with (work / 'go.mod').open('a') as out:
        out.write(f'\nreplace {PKG} => ./gt\n')
    lib = local / 'minecraft'
    replacements = {}

    def overlay(name, code):
        to = work / (name + '.txt')
        to.write_text(code, encoding='utf8')
        replacements[str(lib / name)] = str(to)

    def change(code, old, new):
        if code.count(old) != 1:
            raise RuntimeError((v, old))
        return code.replace(old, new)

    code = (lib / 'conn.go').read_text()
    code = change(code, 'pkData, err := parseData(data, conn)', '''data = CrossBindTest(false, data)
    if data == nil {return nil}
    pkData, err := parseData(data, conn)''')
    code = change(code, 'conn.bufferedSend = append(conn.bufferedSend, append([]byte(nil), buf.Bytes()...))', '''out := CrossBindTest(true, buf.Bytes())
        if out != nil {conn.bufferedSend = append(conn.bufferedSend, append([]byte(nil), out...))}''')
    overlay('conn.go', code + '\nvar CrossBindTest func(bool, []byte) []byte\n')
    dial = '''package main
import ("context";"github.com/sandertv/gophertunnel/minecraft")
func dial(ctx context.Context, d minecraft.Dialer, addr, net string) (*minecraft.Conn,error){
    if net == "raknet" {return d.DialContext(ctx,"raknet",addr)}
'''
    if v >= 2193:
        if v < 2259:
            latest = source.parent / 'probe'
            netver = re.search(r'github.com/df-mc/go-nethernet (\S+)', (latest / 'go.mod').read_text())[1]
            mod = (work / 'go.mod').read_text()
            (work / 'go.mod').write_text(re.sub(r'github.com/df-mc/go-nethernet v\S+', 'github.com/df-mc/go-nethernet ' + netver, mod))
            with (work / 'go.sum').open('ab') as out:
                out.write((latest / 'go.sum').read_bytes())
            data = (lib / 'nethernet.go').read_text()
            data = change(data, 'if n.Dialer.Identity == nil {', '''if token=="" && n.Dialer.Identity==nil {
                identity, err:=nethernet.SelfSignedIdentity(privateKey,"https://authorization.franchise.minecraft-services.net/")
                if err!=nil {return nil,err}
                n.Dialer.Identity=identity
            }
            if n.Dialer.Identity == nil {''')
            overlay('nethernet.go', data)
            overlay('dial.go', change((lib / 'dial.go').read_text(), 'network.(identityDialer); ok && token != ""', 'network.(identityDialer); ok'))
        dial = dial.replace('import (', 'import ("github.com/df-mc/go-nethernet/endpoint";"github.com/df-mc/go-nethernet";"github.com/pion/webrtc/v5";')
        dial += """settings:=nethernet.NewSettingEngine()
    settings.SetIncludeLoopbackCandidate(true)
    cfg:=minecraft.NetherNet{Signaling:endpoint.NewClient(),Dialer:nethernet.Dialer{API:webrtc.NewAPI(webrtc.WithSettingEngine(settings))}}
    return d.DialContextNetwork(ctx,cfg,"http://"+addr)
}
"""
    else:
        dial += 'panic("unsupported network")\n}\n'
    (work / 'dial.go').write_text(dial)
    (work / 'overlay.json').write_text(json.dumps({'Replace': replacements}))
    shutil.copy2(Path(__file__).with_name('client.go'), work)
    exe = LAB / f'probe{v}.exe'
    subprocess.run(['go', 'build', '-p', '2', '-mod=mod', '-overlay=overlay.json', '-o', exe, '.'],
                   cwd=work, check=True, env=dict(os.environ, GOPROXY='off', GOWORK='off'))
    if int(subprocess.check_output([exe])) != v:
        raise ValueError('client protocol mismatch')
    print('built', v, version, flush=True)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--gateway']:
        for protocol in map(int, sys.argv[2:]):
            gateway_probe(protocol)
    elif sys.argv[1:] == ['--bridge']:
        for protocol in sorted(v for v in VERSIONS if v < 2168):
            bridge_probe(protocol)
    else:
        for protocol in (map(int, sys.argv[1:]) if sys.argv[1:] else VERSIONS):
            build(protocol)

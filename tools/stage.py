import argparse
import ctypes
import json
import shutil
import subprocess
import tomllib
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'target/crossbind-dist'
LAYOUT = 0x6EDEE61B


def check_abi(dll, client):
    mod = ctypes.CDLL(str(dll))
    if any(hasattr(mod, name) for name in ('pier_main', 'pier_main_v1', 'pier_main_v2')):
        raise ValueError('obsolete Pier entry point')
    entry = mod.pier_main_v3
    entry.argtypes = (ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p)
    entry.restype = ctypes.c_bool
    table = (ctypes.c_uint32 * 12)()
    if entry(None, None, table) or table[:4] != [48, 3, int(client), LAYOUT]:
        raise ValueError(f'invalid Pier v3 header or platform: {table[:4]}')
    print(f'pier_main_v3: ABI {table[1]}, flags {table[2]}, layout {table[3]:08X}')


def stage(side, out, tag):
    manifest = json.loads((ROOT / 'manifest.json').read_text(encoding='utf8'))
    cargo = tomllib.loads((ROOT / 'crates/crossbind-mod/Cargo.toml').read_text(encoding='utf8'))
    lip = tomllib.loads((ROOT / 'lip.toml').read_text(encoding='utf8'))
    tooth = json.loads((ROOT / 'tooth.json').read_text(encoding='utf8'))
    versions = {manifest['version'], cargo['package']['version'], tooth['version'], lip['version']}
    if tag:
        versions.add(tag.removeprefix('v'))
    if len(versions) != 1 or manifest['minecraft']['abi_version'] != 3:
        raise ValueError(f'inconsistent version or ABI: {versions}')
    client = side == 'client'
    dll = ROOT / 'target/release/crossbind.dll'
    check_abi(dll, client)
    manifest['platform'] = side
    if client:
        manifest['minecraft']['levilamina_version'] = '26.60.7'
    out.mkdir(exist_ok=True, parents=True)
    files = [dll, ROOT / 'README.md', ROOT / 'INTEROP.md', ROOT / 'LICENSE']
    if not client:
        files.append(ROOT / 'tools/crossbind-debug.cmd')
        helper = dll.with_name('crossbind-transport.exe')
        subprocess.run(['go', 'build', '-mod=readonly', '-p', '2', '-ldflags=-s -w', '-o', helper, '.'],
                       cwd=ROOT / 'tools/transport', check=True)
        files.append(helper)
    for src in files:
        shutil.copy2(src, out)
    (out / 'manifest.json').write_text(json.dumps(manifest, indent=4) + '\n', encoding='utf8')
    names = ['manifest.json', *(src.name for src in files)]
    packages = {f'crossbind-{side}-windows-x64.zip': names}
    if not client:
        native = f"crossbind-nethernet-{manifest['version']}-windows-x64.zip"
        packages[native] = [name for name in names if name != 'crossbind-transport.exe']
    for filename, entries in packages.items():
        with ZipFile(DIST / filename, 'w', ZIP_DEFLATED) as archive:
            for name in entries:
                archive.write(out / name, name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('side', choices=['server', 'client'])
    parser.add_argument('--out', type=Path)
    parser.add_argument('--tag')
    args = parser.parse_args()
    DIST.mkdir(parents=True, exist_ok=True)
    stage(args.side, args.out or DIST / args.side, args.tag)

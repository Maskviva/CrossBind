import argparse
import hashlib
import io
import os
import subprocess
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEPLOY = ROOT / 'deploy/gateway'
DIST = ROOT / 'target/crossbind-dist'
BINARIES = ('crossbind-gateway', 'crossbind-transport')


def stage(binaries, dist):
    files = {name: (binaries / name).read_bytes() for name in BINARIES}
    for name, payload in files.items():
        if payload[:6] != b'\x7fELF\x02\x01' or payload[18:20] != b'>\x00':
            raise ValueError(f'{name} is not a Linux amd64 ELF')
    for name in ['Dockerfile', '.dockerignore', 'compose.crossbind.yaml', 'README.md']:
        files[name] = (DEPLOY / name).read_bytes().replace(b'\r\n', b'\n')
    files['LICENSE'] = (ROOT / 'LICENSE').read_bytes()
    files['SHA256SUMS'] = ''.join(f'{hashlib.sha256(data).hexdigest()}  {name}\n' for name, data in files.items()).encode()
    dist.mkdir(exist_ok=True, parents=True)
    archive = dist / 'crossbind-gateway-linux-amd64.tar.gz'
    with tarfile.open(archive, 'w:gz') as out:
        for name, data in files.items():
            info = tarfile.TarInfo('crossbind-gateway/' + name)
            info.mode = 0o755 if name in BINARIES else 0o644
            info.size = len(data)
            out.addfile(info, io.BytesIO(data))
    checksum = f'{hashlib.sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n'
    archive.with_name(archive.name + '.sha256').write_bytes(checksum.encode())
    print(checksum, end='')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--bin-dir', type=Path, default=ROOT / 'target/x86_64-unknown-linux-gnu/release')
    parser.add_argument('--out', type=Path, default=DIST)
    parser.add_argument('--build-transport', action='store_true')
    args = parser.parse_args()
    if args.build_transport:
        env = dict(os.environ, CGO_ENABLED='0', GOOS='linux', GOARCH='amd64', GOWORK='off')
        subprocess.run(['go', 'build', '-p', '2', '-mod=readonly', '-trimpath', '-ldflags=-s -w', '-o',
                        (args.bin_dir / 'crossbind-transport').resolve(), '.'],
                       cwd=ROOT / 'tools/transport', env=env, check=True)
    stage(args.bin_dir, args.out)

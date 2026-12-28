import base64
import collections
import csv
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / 'bds server'
EXE = ROOT / 'target/debug/examples/replay'
IDS = {11, 12, 13, 15, 21, 30, 31, 32, 39, 49, 50, 52, 58, 119, 144, 145, 147, 148, 162, 174, 175}


def read_sessions():
    checked = {}
    for name in ['sessions', 'history']:
        with (LAB / f'analysis/data/{name}.tsv').open(encoding='utf-8-sig') as f:
            for row in csv.DictReader(f, delimiter='\t'):
                checked[row['packets_sha256']] = int(row['protocol'])
    sessions = []
    for file in sorted(LAB.glob('*/bedrock_server/plugins/joincapture/captures/*/packets.jsonl')):
        with file.open('rb') as f:
            digest = hashlib.file_digest(f, 'sha256').hexdigest()
            if digest not in checked:
                continue
            source = checked.pop(digest)
            f.seek(0)
            rows = []
            for line in f:
                row = json.loads(line)
                if row['packet_id'] in IDS:
                    if row['protocol_version'] != source:
                        raise ValueError('wrong source')
                    rows.append((row['direction'] == 'client_to_server', row['packet_id'], base64.b64decode(row['payload_base64'], validate=True)))
            sessions.append((source, rows))
    if checked:
        raise ValueError('unverified or missing source')
    return sessions


def run(sessions, dest, module):
    input_data = bytearray()
    frames = []
    target = next(rows for v, rows in sessions if v == dest)
    startup = [(pid, data) for up, pid, data in target if not up and pid in {119, 145, 162}]
    if {pid for pid, _ in startup} != {119, 145, 162}:
        raise ValueError('missing destination catalogs')
    for source, rows in sessions:
        if source == dest:
            continue
        input_data.extend(struct.pack('<BHI', 2, source, dest))
        if any(up for up, _, _ in rows):
            for pid, data in startup:
                input_data.extend(struct.pack('<BHI', 3, pid, len(data)))
                input_data.extend(data)
        for up, pid, data in rows:
            frames.append((source, up, pid))
            input_data.extend(struct.pack('<BHI', up, pid, len(data)))
            input_data.extend(data)
    raw = subprocess.run([EXE], input=input_data, capture_output=True, check=True)
    if raw.stderr:
        print(raw.stderr.decode()[:900])
    dropped = collections.Counter()
    records = bytearray()
    offset = 0
    with (ROOT / f'crates/bedrock-protocol/data/captured/v{dest}.tsv').open() as f:
        shield = next(int(line.split('\t')[2]) for line in f if line.startswith('item\tminecraft:shield\t'))
    for source, up, pid in frames:
        length, = struct.unpack_from('<I', raw.stdout, offset)
        offset += 4
        if length == 0xffffffff:
            dropped[source, pid] += 1
            continue
        payload = raw.stdout[offset:offset+length]
        offset += length
        records.extend(json.dumps(dict(Id=pid, Up=up, Data=base64.b64encode(payload).decode(), Shield=shield, Version=dest)).encode() + b'\n')
    assert offset == len(raw.stdout)
    print(f'v{dest} frames={len(frames)} dropped={dict(dropped)}', flush=True)
    result = subprocess.run(['go', 'run', '-mod=readonly', ROOT / 'tools/replay/check.go'], cwd=module, input=records, env=dict(os.environ, GOWORK='off', GOPROXY='off'))
    return not dropped and result.returncode == 0


if __name__ == '__main__':
    subprocess.run(['cargo', 'build', '--offline', '-j', '2', '-p', 'bedrock-translator', '--example', 'replay'], check=True, cwd=ROOT)
    captures = read_sessions()
    print(f'sessions={len(captures)} samples={sum(len(rows) for _, rows in captures)} ids={sorted({pid for _, rows in captures for _, pid, _ in rows})}', flush=True)
    results = []
    for option in sys.argv[1:]:
        version, module = option.split('=', 1)
        results.append(run(captures, int(version), Path(module).resolve()))
    sys.exit(0 if results and all(results) else 1)

import csv
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BDS = ROOT / 'bds server'
DATA = ROOT / 'crates/bedrock-protocol/data'


def snapshots():
    with (BDS / 'analysis/data/sessions.tsv').open(encoding='utf-8-sig') as f:
        wanted = {row['packets_sha256']: row for row in csv.DictReader(f, delimiter='\t')}
    for path in sorted(BDS.glob('*/bedrock_server/plugins/joincapture/captures/*/verification.json')):
        v = json.loads(path.read_text(encoding='utf-8'))
        digest = v['packets_sha256']
        if digest not in wanted:
            continue
        row = wanted.pop(digest)
        with path.with_name('packets.jsonl').open('rb') as f:
            if hashlib.file_digest(f, 'sha256').hexdigest() != digest:
                raise ValueError(f'Changed packet archive: {path.parent}')
        if v['dropped_packets'] or str(v['protocol_version']) != row['protocol'] or v['reason'] != 'player_quit':
            raise ValueError(f'Invalid capture: {path.parent}')
        yield path.parent, row
    if wanted:
        raise ValueError('Missing verified sessions')


def table(directory, row, kind, count):
    data = json.loads((directory / 'tables' / f'{kind}.json').read_text(encoding='utf-8'))
    entries = data['entries']
    if str(data['protocol_version']) != row['protocol'] or len(entries) != int(row[count]):
        raise ValueError(f'Inconsistent {kind} snapshot')
    result = {e['identifier']: e for e in entries}
    if len(result) != len(entries) or any(not k.startswith('minecraft:') for k in result):
        raise ValueError(f'Unexpected identifier in {kind}')
    return result


def export():
    output = {}
    for directory, row in snapshots():
        p = int(row['protocol'])
        items = table(directory, row, 'items', 'items')
        blocks = table(directory, row, 'blocks', 'startup_blocks')
        actors = table(directory, row, 'entities', 'entities')
        if 'minecraft:bat' not in actors or 'minecraft:dirt' not in blocks or not {'minecraft:bat_spawn_egg', 'minecraft:dirt'} <= items.keys():
            raise ValueError(f'Incomplete v{p} snapshot')
        lines = ['kind\tidentifier\tid']
        for kind, values, field in [('item', items, 'network_id'), ('block', blocks, 'default_runtime_id'), ('actor', actors, None)]:
            for name, value in sorted(values.items()):
                lines.append(f'{kind}\t{name}\t{value[field] if field else "-"}')
        content = '\n'.join(lines) + '\n'
        if output.setdefault(p, content) != content:
            raise ValueError(f'Snapshots disagree for v{p}')
    dest = DATA / 'captured'
    dest.mkdir(exist_ok=True)
    for p, content in sorted(output.items()):
        (dest / f'v{p}.tsv').write_text(content, encoding='utf-8', newline='\n')
        print(f'v{p}: {len(content.splitlines()) - 1} rows')


if __name__ == '__main__':
    export()

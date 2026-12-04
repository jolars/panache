"""Compare a bounded sample with cmark and Pandoc for manual triage."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from functools import partial
import json
import random
import re
import subprocess
import xml.etree.ElementTree as ET

from corpus import FIXED_SEED

ORACLES = {
    'commonmark': ['cmark', '--to', 'xml'],
    'pandoc': ['pandoc', '--from', 'markdown', '--to', 'json'],
}


def normalize_inline(parts):
    merged = []
    for part in parts:
        if isinstance(part, str) and merged and isinstance(merged[-1], str):
            merged[-1] += part
        else:
            merged.append(part)
    return [re.sub(r'[\t\n\r ]+', ' ', part) if isinstance(part, str) else part for part in merged]


def commonmark_tree(node):
    tag = node.tag.rsplit('}', 1)[-1]
    if tag == 'softbreak':
        return ' '
    if tag == 'text':
        return node.text or ''
    attrs = {key: value for key, value in node.attrib.items()
             if key not in ('{http://www.w3.org/XML/1998/namespace}space', 'delim')}
    literal = node.text if tag in ('code', 'code_block', 'html_inline', 'html_block') else None
    return tag, attrs, literal, normalize_inline(map(commonmark_tree, node))


def pandoc_tree(node):
    if isinstance(node, list):
        parts = list(map(pandoc_tree, node))
        if all(isinstance(part, dict) and 't' in part for part in node):
            return normalize_inline(parts)
        return parts
    if isinstance(node, dict):
        if node.get('t') in ('Space', 'SoftBreak'):
            return ' '
        if node.get('t') == 'Str':
            return node['c']
        return {key: pandoc_tree(value) for key, value in node.items() if key != 'pandoc-api-version'}
    return node


def run(command, source, workdir):
    process = subprocess.run(command, input=source, cwd=workdir, capture_output=True, timeout=15)
    if process.returncode:
        detail = process.stderr.decode(errors='replace')
        raise ValueError(f'{command[0]} exited {process.returncode}: {detail}')
    return process.stdout


def compare_case(case, *, binary, workdir, configs):
    flavor, source = case['flavor'], case['input'].encode()
    record = dict(case)
    phase = 'format'
    try:
        preset = case.get('preset')
        settings = ['--config', configs / f'{preset}.toml'] if preset else ['--isolated']
        command = [binary, '--no-cache', *settings, '--flavor', flavor, 'format', '-']
        formatted = run(command, source, workdir)
        if formatted == source:
            return None
        record['formatted'] = formatted.decode()
        parse = commonmark_tree if flavor == 'commonmark' else pandoc_tree
        decode = ET.fromstring if flavor == 'commonmark' else json.loads
        phase = 'parse input'
        before = parse(decode(run(ORACLES[flavor], source, workdir)))
        phase = 'parse formatted output'
        after = parse(decode(run(ORACLES[flavor], formatted, workdir)))
    except (OSError, ValueError, ET.ParseError, subprocess.TimeoutExpired) as error:
        return dict(record, result='error', phase=phase, error=str(error))
    if before != after:
        return dict(record, result='difference', before=before, after=after)
    return None


def compare_semantics(binary, workdir, results, sources, seed, workers, curated):
    cases = [dict(case, origin='curated') for case in curated]
    for origin, origin_seed in (('fixed', FIXED_SEED), ('rotating', seed)):
        names = sorted(name for name, group in sources.items() if group == origin)
        for name in random.Random(origin_seed).sample(names, min(256, len(names))):
            source = (workdir / 'corpus' / name).read_bytes().decode()
            cases.extend(
                dict(flavor=flavor, case=name, input=source, origin=origin)
                for flavor in ORACLES
            )

    versions = {}
    for flavor, command in ORACLES.items():
        try:
            versions[flavor] = run([command[0], '--version'], b'', workdir).decode().splitlines()[0]
        except (OSError, ValueError, subprocess.TimeoutExpired) as error:
            versions[flavor] = str(error)
    (results / 'semantic-versions.json').write_text(
        json.dumps(versions, indent=2) + '\n', encoding='utf-8'
    )

    compare = partial(compare_case, binary=binary, workdir=workdir,
                      configs=results / 'configs')
    counts = Counter()
    with ThreadPoolExecutor(max_workers=workers) as pool, (results / 'semantic-findings.jsonl').open(
        'w', encoding='utf-8'
    ) as output:
        for record in pool.map(compare, cases):
            if record:
                counts[record['result']] += 1
                print(json.dumps(record, ensure_ascii=False), file=output)
    return (f'Semantic comparisons are report-only. {len(cases):,} cases checked, '
            f'{counts["difference"]:,} differences and {counts["error"]:,} comparison errors.')

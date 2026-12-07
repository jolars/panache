"""Run Panache's parser round-trip and two-pass formatter checks in batches."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from functools import partial
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from corpus import FIXED_SEED, fixed_cases, rotating_cases
from semantics import compare_semantics

HERE = Path(__file__).resolve().parent
YAML_SUITE = HERE.parents[1] / 'crates/panache-parser/tests/fixtures/yaml-test-suite'

PRESETS = {
    'default': '',
    'preserve': '[format]\nwrap = "preserve"\n',
    'sentence': '[format]\nwrap = "sentence"\nline-width = 25\n',
    'semantic': '[format]\nwrap = "semantic"\nline-width = 25\n',
    'reflow': '[format]\nwrap = "reflow"\nline-width = 25\nmath = "reflow"\n',
    'wide': '[format]\nwrap = "reflow"\nline-width = 110\n',
    'smart': '[format]\nwrap = "reflow"\nline-width = 25\nsmart-punctuation = "unicode"\n',
    'math': '[format]\nmath = "reflow"\nmath-delimiter-style = "dollars"\nline-width = 20\n',
    'mathpreserve': '[format]\nmath = "preserve"\nmath-delimiter-style = "dollars"\nline-width = 20\n',
}
PROFILES = {
    'pandoc': tuple(PRESETS),
    'quarto': ('default', 'reflow', 'preserve', 'math', 'smart'),
    'commonmark': ('default', 'reflow', 'preserve', 'sentence', 'semantic'),
    'gfm': ('default', 'reflow', 'sentence'),
    'jupyter': ('default', 'reflow', 'math', 'mathpreserve'),
    **dict.fromkeys(('myst', 'vitepress', 'rmarkdown', 'hugo', 'mdsvex', 'multimarkdown'),
                    ('default', 'reflow')),
}


def load_rows(path):
    return [json.loads(line) for line in path.read_text(encoding='utf-8').split('\n') if line]


def write_rows(path, rows):
    with path.open('w', encoding='utf-8') as output:
        for row in rows:
            print(json.dumps(row, ensure_ascii=False), file=output)


def case_name(source):
    return sha256(source.encode()).hexdigest()[:20] + '.md'


def prepare_corpus(workdir, rotating_seed, baseline):
    folder = workdir / 'corpus'
    folder.mkdir()
    sources = {}
    for origin, cases in (
        ('fixed', (body + '\n' for body in fixed_cases(YAML_SUITE))),
        ('baseline', (row['input'] for row in baseline)),
        ('rotating', (body + '\n' for body in rotating_cases(rotating_seed))),
    ):
        for source in cases:
            name = case_name(source)
            if name in sources:
                continue
            sources[name] = origin
            (folder / name).write_bytes(source.encode())
    return sources


def scan_profile(profile, *, binary, workdir, results, input_count):
    flavor, preset = profile
    name = f'{flavor}-{preset}'
    command = [
        binary, '--no-cache', '--config', results / 'configs' / f'{preset}.toml',
        '--flavor', flavor, 'debug', 'format', '--checks', 'all', '--json',
        '--dump-dir', results / 'passes' / name, 'corpus',
    ]
    process = subprocess.run(command, cwd=workdir, capture_output=True, timeout=600)
    if process.stderr:
        (results / f'{name}.stderr.log').write_bytes(process.stderr)
    try:
        report = json.loads(process.stdout)
        failures = report['failures']
        if (
            report['files_checked'] != input_count
            or report['failure_count'] != len(failures)
            or process.returncode != int(bool(failures))
        ):
            raise ValueError(f'checked {report["files_checked"]} of {input_count} inputs')
    except (ValueError, KeyError) as error:
        detail = process.stderr.decode(errors='replace') or str(error)
        raise RuntimeError(f'{name} scan incomplete: {detail}') from error
    print(f'{name}: {input_count} inputs, {len(failures)} failures', flush=True)
    return name, failures


def classify_failures(reports, sources, baseline):
    remaining = set(baseline)
    for profile, failures in reports:
        for failure in failures:
            file = Path(failure['file']).name
            kind = failure['kind']
            origin = sources[file]
            key = (profile, file)
            if kind == 'idempotency' and key in remaining:
                status = 'known'
                remaining.remove(key)
            else:
                status = 'discovery' if origin == 'rotating' else 'regression'
            yield dict(profile=profile, file=file, kind=kind, origin=origin, status=status,
                       artifacts=f'passes/{profile}/corpus_{file}.{kind}.*.txt')
    for profile, file in sorted(remaining):
        yield dict(profile=profile, file=file, kind='idempotency', origin=sources[file],
                   status='resolved')


def summarize(results, sources, profiles, failures, rotating_seed, semantic_summary):
    counts = Counter(row['status'] for row in failures)
    sizes = Counter(sources.values())
    summary = (
        '# Nightly parser and formatter audit\n\n'
        f'- Fixed seed `{FIXED_SEED}` with {sizes["fixed"]:,} inputs\n'
        f'- Rotating seed `{rotating_seed}` with {sizes["rotating"]:,} additional inputs\n'
        f'- Baseline inputs replayed separately from the generator: {sizes["baseline"]:,}\n'
        f'- {len(sources) * len(profiles):,} input and configuration pairs '
        f'across {len(profiles)} configurations, with both checks on each pair\n'
        f'- {counts["regression"]:,} new fixed-corpus failures\n'
        f'- {counts["discovery"]:,} rotating-corpus discoveries\n'
        f'- {counts["known"]:,} known idempotency failures, {counts["resolved"]:,} resolved\n'
    )
    if semantic_summary:
        summary += f'\n{semantic_summary}\n'
    (results / 'summary.md').write_text(summary, encoding='utf-8')
    print(summary, end='')
    return counts['regression'] > 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--panache-bin', type=Path, required=True)
    parser.add_argument('--results-dir', type=Path, required=True, help='New results directory')
    parser.add_argument('--rotating-seed', type=int,
                        default=int(datetime.now(timezone.utc).strftime('%Y%m%d')))
    parser.add_argument('--workers', type=int, default=4)
    parser.add_argument('--semantics', action='store_true',
                        help='Report cmark and Pandoc differences')
    args = parser.parse_args()

    binary = args.panache_bin.resolve(strict=True)
    results = args.results_dir.resolve()
    config_dir = results / 'configs'
    config_dir.mkdir(parents=True)
    for name, config in PRESETS.items():
        (config_dir / f'{name}.toml').write_text(config, encoding='utf-8')

    baseline = load_rows(HERE / 'idempotency-baseline.jsonl')
    profiles = [(flavor, preset) for flavor, presets in PROFILES.items() for preset in presets]
    expected = {
        (profile, case_name(row['input']))
        for row in baseline
        for profile in row['configurations']
    }
    if {profile for profile, _ in expected} - {f'{flavor}-{preset}' for flavor, preset in profiles}:
        raise ValueError('Idempotency baseline references an unknown profile')

    with TemporaryDirectory(prefix='panache-nightly-') as scratch:
        workdir = Path(scratch)
        sources = prepare_corpus(workdir, args.rotating_seed, baseline)
        scan = partial(scan_profile, binary=binary, workdir=workdir, results=results,
                       input_count=len(sources))
        with ThreadPoolExecutor(max_workers=args.workers) as pool:
            failures = list(classify_failures(pool.map(scan, profiles), sources, expected))
        write_rows(results / 'failures.jsonl', failures)

        semantic_summary = ''
        if args.semantics:
            semantic_summary = compare_semantics(
                binary, workdir, results, sources, args.rotating_seed, args.workers,
                load_rows(HERE / 'semantic-cases.jsonl'),
            )
    return summarize(results, sources, profiles, failures, args.rotating_seed, semantic_summary)


if __name__ == '__main__':
    raise SystemExit(main())

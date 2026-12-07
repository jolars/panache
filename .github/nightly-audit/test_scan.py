import tomllib
import unittest
import xml.etree.ElementTree as ET

from scan import PRESETS, classify_failures
from semantics import commonmark_tree, pandoc_tree


class PresetTests(unittest.TestCase):
    def test_presets_are_complete_config_documents(self):
        self.assertEqual(PRESETS['default'], '')
        expected_options = {
            'reflow': {'wrap': 'reflow', 'line-width': 25, 'math': 'reflow'},
            'wide': {'wrap': 'reflow', 'line-width': 110},
            'math': {'math': 'reflow', 'math-delimiter-style': 'dollars', 'line-width': 20},
        }
        for name, config in PRESETS.items():
            if name == 'default':
                continue
            with self.subTest(preset=name):
                parsed = tomllib.loads(config)
                self.assertEqual(set(parsed), {'format'})
                if name in expected_options:
                    self.assertEqual(parsed['format'], expected_options[name])


class ClassificationTests(unittest.TestCase):
    def test_baseline_matches_only_the_exact_idempotency_pair(self):
        reports = [
            ('pandoc-default', [
                {'file': 'corpus/one.md', 'kind': 'idempotency'},
                {'file': 'corpus/one.md', 'kind': 'losslessness'},
                {'file': 'corpus/two.md', 'kind': 'losslessness'},
            ]),
            ('pandoc-reflow', [{'file': 'corpus/one.md', 'kind': 'idempotency'}]),
        ]
        sources = {'one.md': 'fixed', 'two.md': 'rotating', 'three.md': 'baseline'}
        baseline = {('pandoc-default', 'one.md'), ('pandoc-default', 'three.md')}
        rows = list(classify_failures(reports, sources, baseline))
        self.assertEqual([row['status'] for row in rows],
                         ['known', 'regression', 'discovery', 'regression', 'resolved'])
        self.assertEqual(rows[-1]['file'], 'three.md')


class SemanticTests(unittest.TestCase):
    def test_cmark_normalizes_soft_breaks_and_preserves_literal_space(self):
        def parse(xml):
            return commonmark_tree(ET.fromstring(xml))

        self.assertEqual(parse('<p><text>a b</text></p>'),
                         parse('<p><text>a</text><softbreak/><text>b</text></p>'))
        self.assertNotEqual(parse('<code>a b</code>'), parse('<code>a  b</code>'))

    def test_pandoc_preserves_hard_breaks_and_literal_math_space(self):
        text = {'t': 'Str', 'c': 'x'}
        self.assertEqual(pandoc_tree([text, {'t': 'Space'}, text]),
                         pandoc_tree([text, {'t': 'SoftBreak'}, text]))
        self.assertNotEqual(pandoc_tree([text, {'t': 'Space'}, text]),
                            pandoc_tree([text, {'t': 'LineBreak'}, text]))
        self.assertNotEqual(pandoc_tree({'t': 'Math', 'c': ['InlineMath', r'\verb|a+b|']}),
                            pandoc_tree({'t': 'Math', 'c': ['InlineMath', r'\verb|a + b|']}))

"""Generate small Markdown inputs that exercise syntax boundaries."""

from itertools import product
import random

FIXED_SEED = 2530707

BLOCKS = {
    'p': 'alpha text. The next sentence starts here.',
    'ind': '    alpha text',
    'tab': '\tcode here',
    'atx': '## Heading',
    'setext': 'Head\n----',
    'hr': '---',
    'bul': '- item\n- child',
    'bulplus': '+ item',
    'ordered': '1. item\n2. child',
    'num': '5. item',
    'wideord': '99. item\n100. child',
    'alpha': '(a) item\n(b) child',
    'rom': 'iii. item',
    'example': '(@x) item',
    'empty': '-',
    'emptyord': '1.',
    'quote': '> q\n> > r\n>\n> q',
    'quoteblank': '>\n>',
    'bareq': '>',
    'div': '::: {.note}\ntext\n:::',
    'divopen': '::: {.note}',
    'divclose': ':::',
    'fence': '```text\nabc\n```',
    'tilde': '~~~ {.text}\nabc\n~~~',
    'fenceopen': '```',
    'fencequote': '```text\n> abc\n```',
    'fencedindent': ' ```text\n\tline\n ```',
    'fencededent': ' ```text\nline\n```',
    'codeattr': '``` {.text #a .tag k="v"}\nabc\n```',
    'emptyfence': '```\n```',
    'ref': '[x]: /a',
    'refspace': '[x]:  /a   "a title"',
    'def': 'term\n: definition',
    'foot': '[^x]: note',
    'footmulti': '[^x]: note\n\n    another',
    'abbr': '*[xx]: a term',
    'attr': '{#x .s}',
    'html': '<details>\ntext\n</details>',
    'htmldiv': '<div class="note">\ntext\n</div>',
    'htmlclose': '</div>',
    'comment': '<!-- comment -->',
    'commentmulti': '<!--\ncomment\n-->',
    'ignore': '<!-- panache-ignore-format-start -->\nb    c\n<!-- panache-ignore-format-end -->',
    'math': '$$\na + b=c + d\n$$',
    'inline': 'Some  *bold* with  `c` and $a+b$ and trailing spaces  ',
    'link': '[some text](<foo bar> "title") and ![alt](url)',
    'refuse': '[one] [x] [^x]',
    'q': '"a"... -- b --- and x.',
    'pipe': '| A | B |\n| :-- | --: |\n| a | b |',
    'pipe2': 'A | B\n--|--\nc | d',
    'tablecap': ': Caption',
    'multi': '------- -----\nA       B\n------- -----\na       b\n------- -----',
    'lineblock': '| hi\n|    bye',
    'blank': '',
    'marker': '*',
    'stringsep': 'before\\\nafter',
    'utf': '饅頭。 sushi. 右。',
    'container': '::: tip\ntext\n:::',
    'task': '- [ ] foo\n- [x] bar',
    'chunk': '```{r}\n#| echo: false\n1 + 2\n```',
    'rchunk': '```{r my_chunk, echo=FALSE}\n1 + 2\n```',
    'colonfence': ':::{note}\ntext\n:::',
    'directive': '```{note}\n:class: special\ntext\n```',
    'hugo': '{{< a "b" >}}',
    'quarto': '{{< meta title >}}',
    'yaml': '---\ntitle: ok\n---',
    'rawtex': '\\begin{equation}\na=b\n\\end{equation}',
    'robustlink': '[a]\n  [x]',
    'bulletstar': '* item',
    'listltr': 'a. item',
    'htmlcode': '<pre>\n   \tfoo\n</pre>',
}


def block_cases():
    leading = (
        'p', 'quote', 'quoteblank', 'div', 'divopen', 'bul', 'num', 'wideord',
        'empty', 'foot', 'pipe', 'fence', 'fencedindent', 'html', 'yaml', 'atx',
        'setext', 'ind', 'listltr', 'chunk', 'rchunk',
    )
    for first, second, separator in product(leading, BLOCKS, ('\n', '\n\n')):
        yield BLOCKS[first] + separator + BLOCKS[second]

    openings = ('> ', '- ', '10. ', '')
    continuations = ('> ', '  ', '    ', '\t', '')
    endings = ('\nlast', '\n\nlast')
    for body, opening, continuation, ending in product(
        BLOCKS.values(), openings, continuations, endings
    ):
        first, *rest = body.split('\n')
        yield opening + first + ''.join('\n' + continuation + line for line in rest) + ending


def wrapping_cases():
    starts = (
        'prefix prefix prefix prefix', 'Dr. Met Mr. Alpha.', '饅頭饅頭饅頭夀',
        '[start sentence.](url) and all fine.',
    )
    middles = (
        '- item', '+ item', '> quote', '```cod', '~~~cod', '[x]: url', '[^f]: hi',
        '(@Lab) ex', 'a. a', '(i) item', '1. item', '2. item', '## hh', '| a',
        '@sec-a', '-- b', 'x.. why', '[a](u "b.") more.', '[x]{.unnamed}',
        '`a    b`', '*xx*', r'\| x', r'\$a+b$', r'\*xx*', '<span>a b c.</span>',
        '\\texttt{a \nb}', ': definition', ':::', '::: note', '[^a b]', 'é ̀.',
        '“Is it?” yes.',
    )
    endings = ('\nLast part', ' more words here after sentence.', '')
    for start, middle, end in product(starts, middles, endings):
        yield f'{start} {middle}{end}'


def metadata_cases():
    indicators = ('>-', '|+', '|2-', '>- # comment', '>', '|', '>+', '|4', '|4+')
    multiline = (
        'hello\nworld', '*a*   b {x}', '- item\n  > child\n  tail', '---\nxyz',
        'one: two', 'a: b\n# c',
        'A. Long prose line with enough content to be wrapped. And another sentence here.',
        'do@something', 'x y',
    )
    for indicator, indent, body in product(indicators, ('  ', '    ', '      '), multiline):
        indented = '\n'.join(indent + line for line in body.split('\n'))
        yield f'---\nfoo: {indicator}\n{indented}\nbar: baz\n---\n\nBody'
        yield f'---\nfoo:\n- {indicator}\n{indented}\n- baz\n---\n\nBody'
        options = '\n'.join('#|' + line for line in indented.split('\n'))
        yield f'```{{python}}\n#| foo: {indicator}\n{options}\nprint(0)\n```'

    values = (
        '{a: 1, b: }', '[one,two,three]', '[one, #comment\n    two]', '&base {a: 1}',
        '"a long  value with a long title with a longer value"', "'line one\n  line two'",
        '"line one\\\n  line two"', '☀☀☀☀☀☀ ☀☀☀☀☀☀☀', '!s v', '{{< var x >}}',
        '---', 'x # c',
    )
    for first, second in product(values, repeat=2):
        yield f'---\nfirst: {first}\nsecond: {second}\n---\nBody\n'
        chunk = f'> ```{{python}}\n> #| first: {first}\n> #| second: {second}\n> print(0)\n> ```'
        yield chunk.replace('\n  ', '\n> #|   ')


def math_cases():
    expressions = (
        'a+=b-c', r'\frac {a  + e} { b - f }', r'\sqrt[1+2] {c}',
        r'\text{a   b}', r'a^b_c \: 2+3', r'\left  (A \middle\vert B\right )',
        r'A\bigg\lvert B\Big|  C', r'\cancelto{a+b}{c+d}', r'a\!+b\quad c',
        r'\begin{cases}a&b\\ c & d\end{cases}',
        r'\begin{matrix} x & y \\ [3pt] a+b & d \end{matrix}',
        r'\tag  { 1 } \label{eq:a}', r'a \hspace{+ 1 pt} b', 'a% commented\n+a^b',
        r'\alpha b+3 \foo {x}', r'\text{words words words words words} + \sum_{i=1}^{n} x_i = 5',
        r'\begin{equation*} a + b = c \end{equation*}', r'\operatorname{a  b}c\,d',
        r'\left.\vphantom{\frac{a}{b}}\right\}',
        r'\mathrel{}\!  A \multicolumn{2}{c}{Hi}', r'\genfrac{(}{)}{1 pt}{1}{a+b}{c}',
        r'a+\overbrace{b=c}^{\text{xxx}}', r'\newcommand{\foo}[2][q]{#1 + #2}\foo [a] {b}',
        r'\rule[+ 1 px]{+ 1 px}{- 3 pt}', r'\begin{aligned}[t] a & = b  \\ && d \end{aligned}',
        r'\lVert A \rVert\dfrac{\partial^2f}{\partial x^2}', 'x 11 a 3 - 1',
        r'c\class {x}{a+b}', 'a + a + a + a = b + b + b + b', 'x\n+ y\n= z\n+ q',
        r'\$a + $ b + c',
    )
    contexts = (
        'before ${}$ after', '$$\n{}\n$$', '> $$\n> {}\n> $$',
        '- $$\n  {}\n  $$', '\\[\n{}\n\\]',
    )
    for expression, template in product(expressions, contexts):
        yield template.format(expression)


def mixed_cases(seed, count):
    rng = random.Random(seed)
    blocks = list(BLOCKS.values())
    for _ in range(count):
        chunks = [rng.choice(blocks) for _ in range(rng.randint(2, 7))]
        separator = '\n' * rng.randint(1, 3)
        body = separator.join(
            (' ' * rng.randint(0, 4) if rng.random() < 0.3 else '') + chunk
            for chunk in chunks
        )
        if rng.random() < 0.12:
            body = body.replace('\n', '\r\n')
        yield body


def yaml_suite_cases(suite):
    for path in sorted(suite.glob('*/in.yaml')):
        if (path.parent / 'error').exists():
            continue
        body = path.read_text(encoding='utf-8').strip('\n')
        if all(line.rstrip() not in ('---', '...') for line in body.split('\n')[1:]):
            content = body.removeprefix('---\n')
            yield f'---\n{content}\n---\n\nBody.'


def fixed_cases(yaml_suite):
    yield from block_cases()
    yield from wrapping_cases()
    yield from metadata_cases()
    yield from math_cases()
    yield from mixed_cases(FIXED_SEED, 2500)
    yield from yaml_suite_cases(yaml_suite)


def rotating_cases(seed):
    yield from mixed_cases(seed, 1000)
    rng = random.Random(seed)
    atoms = ('*', '_', '$', '`', '[^', ']', '{', '}', ' ', '\t', 'é', '\\', '\u2003')
    for _ in range(500):
        body = rng.choice(list(BLOCKS.values()))
        start = rng.randrange(len(body) + 1)
        end = min(start + rng.randrange(4), len(body))
        inserted = ''.join(rng.choices(atoms, k=rng.randrange(1, 5)))
        changed = body[:start] + inserted + body[end:]
        yield changed.replace('\n', rng.choice(('\n', '\r\n', '\r')))

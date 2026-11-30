"""Create two locally reviewable packages for WKWebView and native update checks."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
out = root / 'dist'
out.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory() as directory:
    web = Path(directory)
    (web / 'probe').mkdir()
    (web / 'probe/data.json').write_text(json.dumps({'answer': 42}))
    (web / 'probe/index.html').write_text('<p>folder-index</p>')
    for label in ['one', 'two']:
        (web / 'index.html').write_text((root / 'tests/macos-smoke.html').read_text().replace('Build one', 'Build ' + label))
        subprocess.run([sys.executable, str(root / 'skills/relic/scripts/pack.py'), str(web),
                        str(out / ('macos-check-' + label + '.relic')), '--id', 'relic-macos-check',
                        '--name', 'Relic WKWebView checks'], check=True)

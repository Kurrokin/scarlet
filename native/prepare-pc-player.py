"""Turn the pinned, complete Plyn (PlxNative) source into Scarlet's PC player.

Upstream's layouts, media engines, settings, licences and source notices stay. The app gets an identity of its own, so its
account, profile preferences and runtime files are separate, and pc-player.patch adds what Scarlet's PC page needs: a direct
link to the settings, language choices kept on this TV, the stop question, the coloured buttons, the return to Scarlet when a film
ends (or never came up) and Next for episodes the page grouped itself. Dolby Vision remains upstream's Auto.
"""
import json
import pathlib
import subprocess
import sys

root = pathlib.Path(sys.argv[1]).resolve()
pin = 'afb4b4750bee51a1cc5d09d3bbf64498f33b3cea'     # v0.11.0
if subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip() != pin:
    raise SystemExit('Unexpected PC player source revision')

for name in subprocess.check_output(['git', 'ls-files'], cwd=root, text=True).splitlines():
    file = root / name
    if not file.is_file():
        continue
    try:
        text = file.read_bytes().decode('utf-8')
    except UnicodeError:
        continue
    changed = text.replace('com.beb.plxnative', 'com.aurora.pcplayer').replace('plxstate.', 'apcstate.')
    if changed != text:
        file.write_bytes(changed.encode('utf-8'))

subprocess.run(['git', 'apply', '--whitespace=nowarn', str(pathlib.Path(__file__).with_name('pc-player.patch').resolve())],
               cwd=root, check=True)
for localized in (root / 'pkg/resources').glob('*/appinfo.json'):
    descriptor = json.loads(localized.read_text(encoding='utf-8'))
    descriptor['title'] = 'PC player'
    localized.write_text(json.dumps(descriptor, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print('Prepared the PC player from Plyn 0.11.0')

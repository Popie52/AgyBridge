"""Register the experimental AgyBridge native host for Chrome on Linux."""
import argparse
import json
import os
from pathlib import Path
import re
import shlex
import sys

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--extension-id', required=True)
parser.add_argument('--install', action='store_true', help='Apply registration; otherwise preview only')
args = parser.parse_args()
if sys.platform != 'linux':
    parser.error('This registration utility currently supports Linux only')
if not re.fullmatch(r'[a-p]{32}', args.extension_id):
    parser.error('Invalid Chrome extension ID')
root = Path(__file__).resolve().parent.parent
binary = root / 'target/release/agybridge-daemon'
if not binary.is_file() or not os.access(binary, os.X_OK):
    parser.error('Build the release executable first')
state = Path.home() / '.local/share/agybridge-native-preview'
launcher = state / 'native-host.sh'
manifest_dir = Path.home() / '.config/google-chrome/NativeMessagingHosts'
manifest_path = manifest_dir / 'dev.agybridge.native.json'
manifest = {'name':'dev.agybridge.native','description':'AgyBridge Rust native preview','path':str(launcher),'type':'stdio','allowed_origins':[f'chrome-extension://{args.extension_id}/']}
print(json.dumps(manifest, indent=2))
print('Registration:', manifest_path)
if args.install:
    state.mkdir(mode=0o700, parents=True, exist_ok=True)
    if state.is_symlink() or state.stat().st_uid != os.getuid() or state.stat().st_mode & 0o077:
        parser.error('Native state directory must be private and owned by the current user')
    manifest_dir.mkdir(parents=True, exist_ok=True)
    if launcher.exists() or launcher.is_symlink() or manifest_path.exists() or manifest_path.is_symlink():
        parser.error('Existing registration detected; refusing to overwrite')
    with launcher.open('x') as output:
        output.write('#!/bin/sh\numask 077\nexec ' + shlex.quote(str(binary)) + ' native-persistent-demo ' + shlex.quote(str(state / 'state.sqlite')) + '\n')
    launcher.chmod(0o700)
    with manifest_path.open('x') as output:
        json.dump(manifest, output, indent=2)
    print('Native host registered')
else:
    print('Preview only; no registration changes made')

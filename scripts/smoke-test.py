import json
import pathlib
import subprocess
import sys

binary = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else 'target/release/agybridge-daemon').resolve()
if sys.platform == 'win32' and binary.suffix != '.exe':
    binary = binary.with_suffix('.exe')
request = {'version': 1, 'message_type': 'tool_request', 'request_id': 'portable-test', 'tool': 'synthetic_echo', 'schema_version': 1, 'arguments': {'message': 'AgyBridge portable smoke test'}}
result = subprocess.run([str(binary)], input=json.dumps(request), text=True, capture_output=True, check=True, timeout=10)
response = json.loads(result.stdout)
assert response['status'] == 'completed', response
assert response['result']['message'] == request['arguments']['message'], response
print('PASS: portable executable smoke test')

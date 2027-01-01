# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial
import json,pathlib
for file in ['old/src/tauri/src-tauri/tauri.conf.json','new/src/native/bundle/tauri.conf.json']:
 p=pathlib.Path(file)
 cfg=json.loads(p.read_text())
 cfg['plugins']['updater'].update(pubkey=pathlib.Path('test.key.pub').read_text().strip(),endpoints=['https://localhost:18443/latest-tauri.json'])
 p.write_text(json.dumps(cfg))

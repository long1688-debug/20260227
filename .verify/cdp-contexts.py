# -*- coding: utf-8 -*-
# 枚举 CDP execution contexts 并列出信息
import json, urllib.request
import websocket

req = urllib.request.Request('http://127.0.0.1:9222/json')
with urllib.request.urlopen(req, timeout=5) as r:
    targets = json.loads(r.read().decode('utf-8'))
ws_url = None
for t in targets:
    if t.get('type') == 'page':
        ws_url = t['webSocketDebuggerUrl']
        break
if not ws_url:
    print('NO-TARGET'); raise SystemExit(1)

ws = websocket.create_connection(ws_url, timeout=15, suppress_origin=True)
mid = 0
def cmd(method, params=None):
    global mid
    mid += 1
    ws.send(json.dumps({'id': mid, 'method': method, 'params': params or {}}))
    while True:
        resp = json.loads(ws.recv())
        if resp.get('id') == mid:
            return resp

cmd('Runtime.enable')
# 收集已存在 contexts（通过 evaluate 发现 contextId）
r = cmd('Runtime.evaluate', {'expression': '1', 'returnByValue': True})
print('DEFAULT-EVAL:', json.dumps(r, ensure_ascii=False)[:500])

# 用 Page.getFrameTree 看 frame 结构
r2 = cmd('Page.enable')
r3 = cmd('Page.getFrameTree')
print('FRAME-TREE:', json.dumps(r3, ensure_ascii=False)[:1200])
ws.close()
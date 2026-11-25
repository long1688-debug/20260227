# -*- coding: utf-8 -*-
# 授予摄像头权限 + 点击开始考试
import json, sys, time, urllib.request
import websocket

# 获取 browser ws url
req = urllib.request.Request('http://127.0.0.1:9222/json/version')
with urllib.request.urlopen(req, timeout=5) as r:
    ver = json.loads(r.read().decode('utf-8'))
browser_ws = ver['webSocketDebuggerUrl']
print('BROWSER-WS:', browser_ws)

ws = websocket.create_connection(browser_ws, timeout=15, suppress_origin=True)
mid = 0
def cmd(method, params=None):
    global mid
    mid += 1
    ws.send(json.dumps({'id': mid, 'method': method, 'params': params or {}}))
    while True:
        resp = json.loads(ws.recv())
        if resp.get('id') == mid:
            return resp

# 授予页面摄像头权限（videoCapture）
r = cmd('Browser.grantPermissions', {
    'origin': 'http://127.0.0.1:5181',
    'permissions': ['videoCapture', 'audioCapture']
})
print('GRANT:', json.dumps(r, ensure_ascii=False)[:400])
ws.close()
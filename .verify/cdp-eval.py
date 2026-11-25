# -*- coding: utf-8 -*-
# 通用 CDP 评估：用法 python cdp-eval.py "<js>"
import json, sys, urllib.request
import websocket

def find_target():
    req = urllib.request.Request('http://127.0.0.1:9222/json')
    with urllib.request.urlopen(req, timeout=5) as r:
        targets = json.loads(r.read().decode('utf-8'))
    for t in targets:
        if t.get('type') == 'page':
            return t['webSocketDebuggerUrl']
    return None

ws_url = find_target()
if not ws_url:
    print('NO-CDP-TARGET')
    sys.exit(1)

js = sys.argv[1] if len(sys.argv) > 1 else '1+1'

ws = websocket.create_connection(ws_url, timeout=20, suppress_origin=True)
msg_id = 1
ws.send(json.dumps({'id': msg_id, 'method': 'Runtime.evaluate', 'params': {'expression': js, 'returnByValue': True, 'awaitPromise': True}}))
while True:
    resp = json.loads(ws.recv())
    if resp.get('id') == msg_id:
        if 'result' in resp and 'result' in resp['result']:
            v = resp['result']['result'].get('value')
            print('EVAL-RESULT:', json.dumps(v, ensure_ascii=False) if v is not None else 'null')
        elif 'error' in resp:
            print('EVAL-ERROR:', json.dumps(resp['error'], ensure_ascii=False))
        else:
            print('EVAL-RAW:', json.dumps(resp, ensure_ascii=False)[:1200])
        break
ws.close()
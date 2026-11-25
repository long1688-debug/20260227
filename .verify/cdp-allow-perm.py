# -*- coding: utf-8 -*-
# 列出所有 CDP targets 并对权限对话框点击"允许"
import json, urllib.request
import websocket

req = urllib.request.Request('http://127.0.0.1:9222/json')
with urllib.request.urlopen(req, timeout=5) as r:
    targets = json.loads(r.read().decode('utf-8'))
print('TARGETS:', len(targets))
for t in targets:
    print(' -', t.get('type'), '|', t.get('title'), '|', t.get('url'), '|', t.get('webSocketDebuggerUrl'))

# 找权限对话框 target 并点击"允许"
for t in targets:
    if 'permission-request-dialog' in t.get('url', '') or '想要' in t.get('title', ''):
        ws = websocket.create_connection(t['webSocketDebuggerUrl'], timeout=15, suppress_origin=True)
        mid = 1
        js = """
        (() => {
          const btns = [...document.querySelectorAll('button')];
          const allow = btns.find(b => /允\\u8bb8|\\u5141\\u8bb8/.test(b.textContent));
          const texts = btns.map(b => b.textContent.trim());
          if (allow) { allow.click(); return {ok:true, texts}; }
          return {ok:false, texts};
        })()
        """
        ws.send(json.dumps({'id': mid, 'method': 'Runtime.evaluate', 'params': {'expression': js, 'returnByValue': True}}))
        while True:
            resp = json.loads(ws.recv())
            if resp.get('id') == mid:
                print('DIALOG-RESULT:', json.dumps(resp, ensure_ascii=False)[:800])
                break
        ws.close()
        print('CLICKED-ALLOW')
        break
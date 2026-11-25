# -*- coding: utf-8 -*-
# CDP 注入学生端：填写学号/身份证并点击登录
import json, sys, time, urllib.request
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
print('TARGET:', ws_url)

ws = websocket.create_connection(ws_url, timeout=15, suppress_origin=True)
msg_id = 0

def cmd(method, params=None):
    global msg_id
    msg_id += 1
    ws.send(json.dumps({'id': msg_id, 'method': method, 'params': params or {}}))
    while True:
        resp = json.loads(ws.recv())
        if resp.get('id') == msg_id:
            return resp

# 检查页面就绪并注入登录
js = r"""
(() => {
  const setNativeValue = (el, value) => {
    const proto = Object.getPrototypeOf(el);
    const desc = Object.getOwnPropertyDescriptor(proto, 'value');
    if (desc && desc.set) { desc.set.call(el, value); } else { el.value = value; }
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const inputs = document.querySelectorAll('.exam-login-form .el-input__inner');
  const btn = document.querySelector('.exam-login-btn');
  const before = {
    inputCount: inputs.length,
    hasBtn: !!btn,
    url: location.href
  };
  if (inputs.length >= 2 && btn) {
    setNativeValue(inputs[0], 'TEST001');
    setNativeValue(inputs[1], '110101199001011234');
    btn.click();
    return JSON.stringify({ ok: true, ...before });
  }
  return JSON.stringify({ ok: false, ...before });
})()
"""

resp = cmd('Runtime.evaluate', {'expression': js, 'returnByValue': True})
if 'result' in resp and 'result' in resp['result']:
    print('EVAL-RESULT:', resp['result']['result'].get('value'))
else:
    print('EVAL-FULL:', json.dumps(resp, ensure_ascii=False)[:1000])
ws.close()
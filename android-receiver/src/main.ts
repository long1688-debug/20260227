import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import 'element-plus/dist/index.css';
import './styles/global.css';
import router from './router/receiver';
import App from './App.vue';

const __logs: string[] = [];

function addLog(level: string, args: any[]) {
  const msg = args.map(a => {
    if (typeof a === 'object') { try { return JSON.stringify(a); } catch { return String(a); } }
    return String(a);
  }).join(' ');
  const line = `[${new Date().toLocaleTimeString()}] ${level} ${msg}`;
  __logs.push(line);
  if (__logs.length > 100) __logs.shift();
  updateLogPanel();
}

function updateLogPanel() {
  const panel = document.getElementById('__log_panel');
  if (panel) {
    panel.textContent = __logs.join('\n');
    panel.scrollTop = panel.scrollHeight;
  }
}

['log', 'warn', 'error'].forEach((level) => {
  const orig = (console as any)[level].bind(console);
  (console as any)[level] = (...args: any[]) => {
    orig(...args);
    addLog(level.toUpperCase(), args);
  };
});

window.addEventListener('error', (e) => {
  addLog('ERROR', ['[全局错误]', e.message, e.error?.stack || '']);
});

window.addEventListener('unhandledrejection', (e) => {
  addLog('ERROR', ['[未处理Promise]', String(e.reason)]);
});

function showLogPanel() {
  if (document.getElementById('__log_container')) return;
  const container = document.createElement('div');
  container.id = '__log_container';
  container.style.cssText = 'position:fixed;top:0;right:0;width:30px;height:30px;background:#222;border-radius:0 0 0 8px;z-index:99998;display:flex;align-items:center;justify-content:center;cursor:pointer;font-size:16px;color:#0f0;font-family:monospace;';
  container.textContent = '📋';
  container.onclick = () => {
    const panel = document.getElementById('__log_panel')!;
    const expanded = panel.style.display === 'block';
    panel.style.display = expanded ? 'none' : 'block';
  };

  const header = document.createElement('div');

  const panel = document.createElement('div');
  panel.id = '__log_panel';
  panel.style.cssText = 'position:fixed;top:30px;right:0;width:400px;height:300px;overflow:auto;padding:8px;color:#0f0;font-size:11px;font-family:monospace;white-space:pre-wrap;background:rgba(0,0,0,0.95);border:1px solid #444;z-index:99999;display:none;';

  container.appendChild(header);
  container.appendChild(panel);
  document.body.appendChild(container);
  updateLogPanel();
}

setTimeout(showLogPanel, 2000);

const app = createApp(App);
app.use(createPinia());
app.use(router);
app.use(ElementPlus);
app.config.errorHandler = (err, _instance, info) => {
  addLog('ERROR', ['[Vue错误]', String(err), info]);
};
app.mount('#app');

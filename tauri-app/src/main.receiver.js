import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import zhCn from 'element-plus/dist/locale/zh-cn.mjs';
import App from './App.vue';
import router from './router/receiver';
import 'element-plus/dist/index.css';
import './styles/dark-theme-overrides.scss';
import './styles/dialog-dark-theme.scss';
import './styles/main.scss';
import '@oem/theme.scss';

const app = createApp(App);
const pinia = createPinia();

window.addEventListener('unhandledrejection', (event) => {
  event.preventDefault();
});
window.addEventListener('error', (event) => {
  event.preventDefault();
});

app.use(pinia);
app.use(router);
app.use(ElementPlus, { locale: zhCn });

app.mount('#app');

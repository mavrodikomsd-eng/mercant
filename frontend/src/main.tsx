import { render } from 'solid-js/web';
import App from './App';
import { reportClientError } from './lib/api';
import './styles/global.css';

// Перехват необработанных JS-ошибок для диагностики в админ-панели
let lastErrAt = 0;
const sendErr = (msg: string, stack = '') => {
  const now = Date.now();
  if (now - lastErrAt < 2000) return;
  lastErrAt = now;
  reportClientError(window.location.pathname, msg, stack);
};

window.addEventListener('error', (e) => {
  sendErr(e.message || 'Uncaught error', e.error?.stack || `${e.filename}:${e.lineno}`);
});

window.addEventListener('unhandledrejection', (e) => {
  const reason = e.reason;
  const msg = reason instanceof Error ? reason.message : String(reason);
  const stack = reason instanceof Error ? reason.stack || '' : '';
  sendErr(msg, stack);
});

const root = document.getElementById('root');

if (!root) {
  throw new Error('Root element not found');
}

render(() => <App />, root);

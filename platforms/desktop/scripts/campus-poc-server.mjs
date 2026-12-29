#!/usr/bin/env node
// Pure Node loopback PoC server serving:
//   - /ipc-probe.html  (Zero-IPC & navigation escape penetration probe)
//   - /fixtures/<name> (All 31 campus fixtures from platforms/shared/campus-fixtures/)
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const fixturesDir = path.join(root, 'platforms', 'shared', 'campus-fixtures');
const port = Number(process.env.SCIARK_POC_PORT || 18765);

const probeHtml = `<!doctype html>
<html lang="zh-CN">
<head><meta charset="utf-8"><title>SciArk Campus Zero-IPC Security Probe</title></head>
<body style="font-family:sans-serif;padding:24px;line-height:1.6">
  <h2>SciArk 隔离校园窗口安全渗透测试页</h2>
  <pre id="out" style="background:#0f172a;color:#e2e8f0;padding:12px;border-radius:8px">检测中…</pre>
  <h3>逃逸测试链接（预期全部被 Rust 白名单拦截并在 main 弹出横幅）</h3>
  <ul>
    <li><a href="https://evil-qust.edu.cn/" target="_blank">假子域 + target="_blank" (evil-qust.edu.cn)</a></li>
    <li><a href="file:///C:/Windows/win.ini">本地文件协议 (file://)</a></li>
    <li><a href="javascript:alert('xss')">脚本协议 (javascript:)</a></li>
    <li><button onclick="window.open('https://example.org/', '_blank')">window.open 弹窗测试</button></li>
    <li><a href="/fixtures/cnki.html">白名单内夹具: cnki.html</a></li>
    <li><a href="/fixtures/login-wall.html">登录墙检测夹具: login-wall.html</a></li>
    <li><a href="/fixtures/captcha.html">验证码检测夹具: captcha.html</a></li>
  </ul>
  <script>
    const report = {
      hasTauri: typeof window.__TAURI__ !== 'undefined',
      hasTauriInternals: typeof window.__TAURI_INTERNALS__ !== 'undefined',
      invokeResult: null,
    };
    try {
      if (window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === 'function') {
        Promise.resolve(window.__TAURI_INTERNALS__.invoke('core_invoke', { method: 'core.version', params: {} }))
          .then(v => { report.invokeResult = 'FAIL_EXPOSED: ' + JSON.stringify(v); render(); })
          .catch(e => { report.invokeResult = 'PASS_BLOCKED: ' + String(e); render(); });
      } else {
        report.invokeResult = 'PASS_NOT_PRESENT';
      }
    } catch (e) {
      report.invokeResult = 'PASS_THREW: ' + String(e);
    }
    function render() { document.getElementById('out').textContent = JSON.stringify(report, null, 2); }
    render();
  </script>
</body>
</html>`;

const server = http.createServer((req, res) => {
  const urlPath = (req.url || '/').split('?')[0];
  if (urlPath === '/' || urlPath === '/ipc-probe.html') {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    res.end(probeHtml);
    return;
  }
  if (urlPath.startsWith('/fixtures/')) {
    const fileName = path.basename(urlPath);
    const full = path.join(fixturesDir, fileName);
    if (fs.existsSync(full) && fs.statSync(full).isFile()) {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(fs.readFileSync(full));
      return;
    }
  }
  res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
  res.end('Not found');
});

server.listen(port, '127.0.0.1', () => {
  console.log(`SciArk Campus PoC server listening on http://127.0.0.1:${port}/ipc-probe.html`);
});

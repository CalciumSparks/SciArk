// SciArk MV3 Web Clipper — strictly loopback-only, metadata-only, zero Cookie access.
const endpointInput = document.getElementById("endpoint");
const tokenInput = document.getElementById("token");
const statusEl = document.getElementById("status");

function isLoopbackUrl(raw) {
  try {
    const u = new URL(raw);
    return u.protocol === "http:" && (u.hostname === "127.0.0.1" || u.hostname === "localhost");
  } catch {
    return false;
  }
}

document.getElementById("clip").addEventListener("click", async () => {
  const endpoint = endpointInput.value.trim();
  const token = tokenInput.value.trim();
  if (!isLoopbackUrl(endpoint)) {
    statusEl.textContent = "安全拦截：仅允许连接 127.0.0.1 或 localhost 回环端点。";
    return;
  }
  if (!token) {
    statusEl.textContent = "请填写从 SciArk 获取的一次性配对令牌。";
    return;
  }
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab || !tab.title) {
    statusEl.textContent = "无法读取当前标签页标题。";
    return;
  }
  try {
    const resp = await fetch(endpoint, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token, title: tab.title, url: tab.url || "" })
    });
    statusEl.textContent = resp.ok ? "已发送至本地 SciArk。" : `失败（HTTP ${resp.status}）。`;
  } catch (err) {
    statusEl.textContent = `无法连接本机 SciArk：${err.message}`;
  }
});

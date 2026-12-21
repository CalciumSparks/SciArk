#!/usr/bin/env node
// Loopback-only OpenAI-compatible mock server for SciArk 0.22 evidence-copilot UI tests.
// Usage: node scripts/mock-model-server.mjs [port]
import http from 'node:http';

const port = Number(process.argv[2] || process.env.MOCK_MODEL_PORT || 8788);
const streamDelayMs = Math.max(0, Number(process.env.MOCK_STREAM_DELAY_MS || 25));

function send(res, status, value) {
  const body = JSON.stringify(value);
  res.writeHead(status, { 'content-type': 'application/json; charset=utf-8', 'content-length': Buffer.byteLength(body) });
  res.end(body);
}

function completion(content, model = 'mock-sciark-1') {
  return {
    id: 'mock-' + Date.now(),
    model,
    choices: [{ index: 0, message: { role: 'assistant', content }, finish_reason: 'stop' }],
    usage: { prompt_tokens: 100, completion_tokens: 40, total_tokens: 140 }
  };
}

async function respondChat(res, body, content, model = 'mock-sciark-1') {
  if (body.stream !== true) return send(res, 200, completion(content, model));
  res.writeHead(200, { 'content-type': 'text/event-stream; charset=utf-8', 'cache-control': 'no-cache' });
  const pieces = [...content].reduce((groups, ch, index) => {
    const g = Math.floor(index / 12);
    (groups[g] ||= []).push(ch);
    return groups;
  }, []).map((chars) => chars.join(''));
  res.write(': sciark mock stream\n\n');
  for (const piece of pieces) {
    res.write('data: ' + JSON.stringify({ id: 'mock-stream', model, choices: [{ index: 0, delta: { content: piece }, finish_reason: null }] }) + '\n\n');
    if (streamDelayMs > 0) await new Promise((resolve) => setTimeout(resolve, streamDelayMs));
  }
  res.write('data: ' + JSON.stringify({
    id: 'mock-stream', model,
    choices: [{ index: 0, delta: {}, finish_reason: 'stop' }],
    usage: { prompt_tokens: 120, completion_tokens: 30, total_tokens: 150 }
  }) + '\n\n');
  res.write('data: [DONE]\n\n');
  res.end();
}

const server = http.createServer(async (req, res) => {
  if (req.method !== 'POST') return send(res, 405, { error: 'method not allowed' });
  let raw = '';
  for await (const chunk of req) {
    raw += chunk;
    if (raw.length > 4 * 1024 * 1024) return send(res, 413, { error: 'too large' });
  }
  let body = {};
  try { body = JSON.parse(raw || '{}'); } catch { return send(res, 400, { error: 'invalid json' }); }

  if (req.url === '/v1/embeddings') {
    const inputs = Array.isArray(body.input) ? body.input : [String(body.input || '')];
    const data = inputs.map((text, index) => {
      const vec = Array.from({ length: 16 }, (_, i) => {
        const raw = (((String(text).length + 1) * (i + 3)) % 17) / 17;
        return Number(raw.toFixed(4));
      });
      return { object: 'embedding', index, embedding: vec };
    });
    return send(res, 200, { object: 'list', model: body.model || 'mock-embed', data, usage: { prompt_tokens: 10, total_tokens: 10 } });
  }

  if (req.url === '/v1/chat/completions') {
    const messages = Array.isArray(body.messages) ? body.messages : [];
    const system = String(messages.find((m) => m.role === 'system')?.content || '');
    const user = String(messages.find((m) => m.role === 'user')?.content || '');
    if (/学术写作审阅者/.test(system)) {
      const paragraph = (user.match(/<paragraph>([\s\S]*?)<\/paragraph>/) || [])[1]?.trim() || '';
      const evidenceBlock = (user.match(/<evidence>([\s\S]*?)<\/evidence>/) || [])[1] || '';
      const passageId = (evidenceBlock.match(/段落\s+(\S+)\s+·/) || [])[1] || '';
      let proposed = paragraph.replace('已有研究表明', '现有研究提示');
      if (proposed === paragraph) proposed = paragraph + '（请核对限定条件）';
      const claimText = paragraph.includes('去除效率依赖投加量和絮凝时间') ? '去除效率依赖投加量和絮凝时间' : '';
      const content = JSON.stringify({
        proposedText: proposed,
        rationale: '把断言语气改为与现有证据强度一致的表述，保留原数字与引文标记。',
        claimText,
        relation: 'support',
        evidencePassageId: passageId,
        score: 0.78
      });
      await respondChat(res, body, content);
      return;
    }
    const answer = '根据课题内证据：絮凝—沉降是水处理中广泛使用的工艺，但其对微塑料等新兴污染物的表现仍需评估 [P1]。现有摘要不足以支持更强因果结论。';
    await respondChat(res, body, answer);
    return;
  }
  return send(res, 404, { error: 'not found' });
});

server.listen(port, '127.0.0.1', () => {
  process.stdout.write('mock-model-server listening on http://127.0.0.1:' + port + '/v1\n');
});

import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';

export function ToolsStation({ project }: { project: ProjectSummary | null }) {
  const [profiles, setProfiles] = useState<Array<Record<string, unknown>>>([]);
  const [memories, setMemories] = useState<Array<Record<string, unknown>>>([]);
  const [skills, setSkills] = useState<Array<Record<string, unknown>>>([]);
  const [workflows, setWorkflows] = useState<Array<Record<string, unknown>>>([]);
  const [mcpClients, setMcpClients] = useState<Array<Record<string, unknown>>>([]);
  const [status, setStatus] = useState('');

  useEffect(() => {
    void loadAll();
  }, [project?.id]);

  async function loadAll() {
    try {
      const [pRes, mRes, sRes, wRes, mcpRes] = await Promise.all([
        invokeCore<{ profiles?: Array<Record<string, unknown>> }>('models.profiles.get').catch(() => ({ profiles: [] })),
        project
          ? invokeCore<{ items?: Array<Record<string, unknown>> }>('memory.list', { projectId: project.id }).catch(() => ({ items: [] }))
          : Promise.resolve({ items: [] }),
        invokeCore<{ skills?: Array<Record<string, unknown>> }>('skills.list').catch(() => ({ skills: [] })),
        invokeCore<{ templates?: Array<Record<string, unknown>> }>('workflow.templates').catch(() => ({ templates: [] })),
        invokeCore<{ clients?: Array<Record<string, unknown>> }>('mcp.client.list').catch(() => ({ clients: [] })),
      ]);
      setProfiles(pRes.profiles ?? []);
      setMemories(mRes.items ?? []);
      setSkills(sRes.skills ?? []);
      setWorkflows(wRes.templates ?? []);
      setMcpClients(mcpRes.clients ?? []);
      setStatus('已读取非密钥配置、记忆、技能、工作流模板与受控 MCP 注册表。');
    } catch (e) {
      setStatus(`加载工具配置失败：${String(e)}`);
    }
  }

  return (
    <div className="p-6 space-y-5 max-w-5xl">
      <div className="flex items-start justify-between">
        <div>
          <div className="text-[11px] font-semibold tracking-wider text-[#6366F1]">工具 · 模型、记忆、技能与 MCP 枢纽</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">系统能力与隐私边界</h1>
        </div>
        <button type="button" className="btn-secondary text-xs" onClick={loadAll}>刷新</button>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#E0E7FF] text-[#4338CA] text-xs">{status}</div>}

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section className="card-raised p-4 space-y-2">
          <h2 className="text-sm font-semibold text-[#0F172A]">模型配置（零密钥 · 仅元数据）</h2>
          {profiles.length === 0 ? (
            <div className="text-xs text-[#64748B]">尚未保存模型配置；密钥由 OS 凭据库按 profileId + origin 保管。</div>
          ) : (
            <ul className="divide-y divide-[#E2E8F0] text-xs">
              {profiles.map((p, idx) => (
                <li key={String(p.id ?? idx)} className="py-2 flex justify-between gap-2">
                  <span className="font-medium text-[#0F172A]">{String(p.name ?? p.id ?? '未命名')}</span>
                  <span className="font-mono-code text-[#64748B]">{String(p.transport ?? 'openai')} · {String(p.model ?? '')}</span>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="card-raised p-4 space-y-2">
          <h2 className="text-sm font-semibold text-[#0F172A]">受控 MCP 客户端注册表（仅回环 / stdio）</h2>
          {mcpClients.length === 0 ? (
            <div className="text-xs text-[#64748B]">暂无已审批外部 MCP 客户端。</div>
          ) : (
            <ul className="divide-y divide-[#E2E8F0] text-xs">
              {mcpClients.map((c, idx) => (
                <li key={String(c.id ?? idx)} className="py-2 flex justify-between gap-2">
                  <span className="font-medium text-[#0F172A]">{String(c.name ?? c.id)}</span>
                  <span className="font-mono-code text-[#64748B] truncate max-w-[200px]">{String(c.endpoint ?? '')}</span>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="card-raised p-4 space-y-2">
          <h2 className="text-sm font-semibold text-[#0F172A]">内置与用户 Markdown 技能（只读不执行脚本）</h2>
          <ul className="divide-y divide-[#E2E8F0] text-xs max-h-56 overflow-y-auto">
            {skills.map((s, idx) => (
              <li key={String(s.name ?? idx)} className="py-1.5">
                <div className="font-medium text-[#0F172A]">{String(s.name ?? 'skill')}</div>
                <div className="text-[#64748B]">{String(s.description ?? '')}</div>
              </li>
            ))}
            {skills.length === 0 && <li className="py-3 text-[#64748B]">暂无技能数据。</li>}
          </ul>
        </section>

        <section className="card-raised p-4 space-y-2">
          <h2 className="text-sm font-semibold text-[#0F172A]">工作流检查点模板（{workflows.length}）与课题记忆（{memories.length}）</h2>
          <ul className="divide-y divide-[#E2E8F0] text-xs max-h-56 overflow-y-auto">
            {workflows.map((w, idx) => (
              <li key={String(w.id ?? idx)} className="py-1.5 flex justify-between">
                <span className="text-[#0F172A]">{String(w.title ?? w.name ?? w.id)}</span>
                <span className="font-mono-code text-[#64748B]">{String(w.kind ?? 'workflow')}</span>
              </li>
            ))}
            {workflows.length === 0 && <li className="py-3 text-[#64748B]">暂无工作流模板。</li>}
          </ul>
        </section>
      </div>
    </div>
  );
}

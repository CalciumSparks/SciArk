import { useEffect, useState } from 'react';
import { desktopApi, invokeCore, isTauriRuntime, type ProjectSummary } from '../lib/core';
import type { SettingsTabId } from '../lib/workbench';

interface JobRow {
  id: string;
  title: string;
  kind: string;
  status: string;
  message?: string;
}

export function ActivityPopover({
  open,
  onClose,
  project,
  onOpenSettings,
}: {
  open: boolean;
  onClose: () => void;
  project: ProjectSummary | null;
  onOpenSettings: (tab: SettingsTabId) => void;
}) {
  const [jobs, setJobs] = useState<JobRow[]>([]);
  const [syncNotice, setSyncNotice] = useState('');
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open || !project?.id || !isTauriRuntime()) return;
    setSyncNotice('');
    void invokeCore<{ jobs?: JobRow[] }>('jobs.list', { projectId: project.id, limit: 8 })
      .then((res) => setJobs(res.jobs ?? []))
      .catch(() => setJobs([]));
  }, [open, project?.id]);

  async function syncIndex() {
    if (!project) return;
    setBusy(true);
    try {
      const res = await invokeCore<{ passages?: number; created?: number }>('index.sync', {
        projectId: project.id,
      });
      setSyncNotice(`索引已同步：${res.passages ?? 0} 段（新增 ${res.created ?? 0}）`);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setSyncNotice(`同步失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  }

  async function cancelJob(id: string) {
    try {
      await desktopApi.jobsCancel(id);
      if (project) {
        const res = await invokeCore<{ jobs?: JobRow[] }>('jobs.list', { projectId: project.id, limit: 8 });
        setJobs(res.jobs ?? []);
      }
    } catch {
      // ignore
    }
  }

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-40" onClick={onClose}>
      <div
        className="absolute top-11 right-16 w-[340px] rounded-xl border border-[#CBD5E1] bg-white shadow-xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-3.5 py-2.5 border-b border-[#E2E8F0] bg-[#F8FAFC] flex items-center justify-between">
          <span className="text-xs font-bold text-[#0F172A]">后台活动与维护</span>
          <button type="button" className="btn-ghost py-0.5 px-1.5" onClick={onClose}>
            关闭
          </button>
        </div>

        <div className="p-3 space-y-3 text-xs">
          <div className="flex items-center justify-between gap-2 p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0]">
            <div className="min-w-0">
              <div className="font-semibold text-[#0F172A]">原文段落索引</div>
              <div className="text-[11px] text-[#64748B] truncate">
                {syncNotice || '保证新导入文献与材料可检索、可摘证'}
              </div>
            </div>
            <button
              type="button"
              className="btn-secondary text-[11px] py-1 px-2.5 shrink-0"
              disabled={!project || busy}
              onClick={() => void syncIndex()}
            >
              {busy ? '同步中…' : '立即同步'}
            </button>
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center justify-between px-0.5">
              <span className="font-semibold text-[#334155]">近期计算任务</span>
              <button
                type="button"
                className="text-[11px] font-medium text-[#0F766E] hover:underline cursor-pointer"
                onClick={() => {
                  onClose();
                  onOpenSettings('compute');
                }}
              >
                全部任务 →
              </button>
            </div>
            {jobs.length === 0 ? (
              <div className="py-4 text-center text-[#64748B]">暂无计算任务记录</div>
            ) : (
              <ul className="divide-y divide-[#E2E8F0] max-h-52 overflow-y-auto">
                {jobs.map((j) => (
                  <li key={j.id} className="py-2 flex items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-medium text-[#0F172A] truncate">{j.title}</div>
                      <div className="text-[11px] text-[#64748B] font-mono-code">
                        {j.kind} · {j.status}
                      </div>
                    </div>
                    {(j.status === 'running' || j.status === 'queued') && (
                      <button
                        type="button"
                        className="btn-danger text-[10.5px] py-0.5 px-2 shrink-0"
                        onClick={() => void cancelJob(j.id)}
                      >
                        取消
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

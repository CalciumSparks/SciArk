import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { ChangeEvent, KeyboardEvent } from 'react'
import {
  ArrowClockwise,
  ArrowDown,
  CaretDown,
  FileCsv,
  FilePy,
  FileRs,
  Files,
  Flask,
  FolderOpen,
  Image,
  Notebook,
  Play,
  Stop,
  TerminalWindow,
  WarningCircle
} from '@phosphor-icons/react'
import type { ComputeJob, JobEvent, JobKind, JobStatus, RuntimeInfo } from '@shared/jobs'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { EmptyState } from '@/components/ui/Field'
import { Segmented } from '@/components/ui/Tabs'
import { getAPI, readableError } from '@/lib/api'
import { cx, formatDate } from '@/lib/format'
import { useActiveProject } from '@/store/app'
import { toast } from '@/store/toast'
import { buildComputeAsset, saveWritingAsset } from '@/lib/writingAssets'
import '@/styles/jobs.css'

/* ------------------------------------------------------------------ */
/* templates                                                           */
/* ------------------------------------------------------------------ */

const PY_SUMMARY = String.raw`"""描述统计：内置样本的均值、中位数与离散度。"""
from statistics import mean, median, pstdev

samples = [12.4, 15.1, 9.8, 14.2, 18.6, 11.3, 16.7, 13.5, 10.9, 17.2]

print("样本量:", len(samples))
print("均值: {:.3f}".format(mean(samples)))
print("中位数: {:.3f}".format(median(samples)))
print("总体标准差: {:.3f}".format(pstdev(samples)))
print("最小值 / 最大值: {:.3f} / {:.3f}".format(min(samples), max(samples)))

with open("summary.txt", "w", encoding="utf-8") as handle:
    handle.write("n={}\nmean={:.3f}\nmedian={:.3f}\n".format(len(samples), mean(samples), median(samples)))

print("已写出 summary.txt")
`

const PY_REGRESSION = String.raw`"""一元线性回归：最小二乘拟合，结果写入 regression.csv。"""
import csv

x = [1, 2, 3, 4, 5, 6, 7, 8]
y = [2.3, 4.1, 6.2, 7.8, 10.1, 12.4, 14.0, 16.3]

n = len(x)
sx = sum(x)
sy = sum(y)
sxx = sum(v * v for v in x)
sxy = sum(a * b for a, b in zip(x, y))
slope = (n * sxy - sx * sy) / (n * sxx - sx * sx)
intercept = (sy - slope * sx) / n

print("斜率: {:.4f}".format(slope))
print("截距: {:.4f}".format(intercept))

with open("regression.csv", "w", newline="", encoding="utf-8") as handle:
    writer = csv.writer(handle)
    writer.writerow(["x", "y", "predicted", "residual"])
    for a, b in zip(x, y):
        predicted = slope * a + intercept
        writer.writerow([a, b, round(predicted, 4), round(b - predicted, 4)])

print("已写出 regression.csv")
`

const PY_PLOT = String.raw`"""分布图：用 matplotlib 画一组样本的直方图，输出 distribution.png。"""
try:
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
except ImportError:
    raise SystemExit("未安装 matplotlib；可在终端执行 pip install matplotlib 后重试。")

samples = [12.4, 15.1, 9.8, 14.2, 18.6, 11.3, 16.7, 13.5, 10.9, 17.2, 12.9, 15.8]

fig, ax = plt.subplots(figsize=(6, 4), dpi=140)
ax.hist(samples, bins=6, color="#244d40", edgecolor="#f2efe6")
ax.set_title("Sample distribution")
ax.set_xlabel("value")
ax.set_ylabel("count")
fig.tight_layout()
fig.savefig("distribution.png")
print("已写出 distribution.png")
`

const R_SUMMARY = String.raw`# 描述统计：内置样本的摘要与分位数
samples <- c(12.4, 15.1, 9.8, 14.2, 18.6, 11.3, 16.7, 13.5, 10.9, 17.2)
cat("样本量:", length(samples), "\n")
print(summary(samples))
cat("标准差:", sd(samples), "\n")
write.csv(data.frame(value = samples), "summary.csv", row.names = FALSE)
cat("已写出 summary.csv\n")
`

const R_REGRESSION = String.raw`# 一元线性回归：lm 拟合并写出系数与预测
x <- c(1, 2, 3, 4, 5, 6, 7, 8)
y <- c(2.3, 4.1, 6.2, 7.8, 10.1, 12.4, 14.0, 16.3)
model <- lm(y ~ x)
print(summary(model))
result <- data.frame(x = x, y = y, fitted = fitted(model), residual = resid(model))
write.csv(result, "regression.csv", row.names = FALSE)
cat("已写出 regression.csv\n")
`

const R_PLOT = String.raw`# ggplot2 分布图：需要先安装 ggplot2
if (!requireNamespace("ggplot2", quietly = TRUE)) {
  stop("未安装 ggplot2；可在 R 中执行 install.packages('ggplot2') 后重试。")
}
library(ggplot2)
samples <- c(12.4, 15.1, 9.8, 14.2, 18.6, 11.3, 16.7, 13.5, 10.9, 17.2, 12.9, 15.8)
p <- ggplot(data.frame(value = samples), aes(x = value)) +
  geom_histogram(bins = 6, fill = "#244d40", color = "#f2efe6") +
  labs(title = "Sample distribution", x = "value", y = "count") +
  theme_minimal()
ggsave("distribution.png", plot = p, width = 6, height = 4, dpi = 140)
cat("已写出 distribution.png\n")
`

interface JobTemplate {
  id: string
  label: string
  hint: string
  title: string
  code: string
}

const TEMPLATES: Record<JobKind, JobTemplate[]> = {
  python: [
    { id: 'custom', label: '自定义脚本', hint: 'Tab 插入两空格 · Ctrl / ⌘ + Enter 提交', title: '', code: '' },
    { id: 'summary', label: '描述统计', hint: '标准库 · 写出 summary.txt', title: '样本描述统计', code: PY_SUMMARY },
    { id: 'regression', label: '线性回归', hint: '最小二乘 · 写出 regression.csv', title: '线性回归拟合', code: PY_REGRESSION },
    { id: 'plot', label: '分布图', hint: 'matplotlib · 写出 distribution.png', title: '样本分布图', code: PY_PLOT }
  ],
  r: [
    { id: 'custom', label: '自定义脚本', hint: 'Tab 插入两空格 · Ctrl / ⌘ + Enter 提交', title: '', code: '' },
    { id: 'summary', label: '描述统计', hint: 'base R · 写出 summary.csv', title: '样本描述统计', code: R_SUMMARY },
    { id: 'regression', label: '线性回归', hint: 'lm() · 写出 regression.csv', title: '线性回归拟合', code: R_REGRESSION },
    { id: 'plot', label: 'ggplot2 图', hint: 'ggplot2 · 写出 distribution.png', title: '样本分布图', code: R_PLOT }
  ]
}

/* ------------------------------------------------------------------ */
/* meta / helpers                                                      */
/* ------------------------------------------------------------------ */

const KINDS: JobKind[] = ['python', 'r']

const KIND_META: Record<JobKind, { label: string; short: string; script: string }> = {
  python: { label: 'Python', short: 'PY', script: 'script.py' },
  r: { label: 'R', short: 'R', script: 'script.R' }
}

const STATUS_META: Record<JobStatus, { label: string; code: string }> = {
  queued: { label: '排队中', code: 'QUEUED' },
  running: { label: '运行中', code: 'RUNNING' },
  succeeded: { label: '已完成', code: 'DONE' },
  failed: { label: '失败', code: 'FAILED' },
  cancelled: { label: '已取消', code: 'CANCELLED' },
  interrupted: { label: '已中断', code: 'INTERRUPTED' }
}

type JobFilter = 'all' | 'active' | 'succeeded' | 'failed'

const FILTERS: { id: JobFilter; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'active', label: '运行中' },
  { id: 'succeeded', label: '已完成' },
  { id: 'failed', label: '失败' }
]

type StreamTab = 'stdout' | 'stderr'
type PendingAction = 'cancel' | 'retry' | 'reveal' | 'writing'

const LOG_VIEW_LIMIT = 60_000
/** 与主进程 MAX_STREAM_CHARS 对齐，避免长时间运行时渲染进程无限累积。 */
const STREAM_BUFFER_LIMIT = 240_000
/** 行号栏只为前若干行建 DOM；超长脚本仍可提交，但不值得为它渲染数万个节点。 */
const MAX_GUTTER_LINES = 2_000

function matchesFilter(job: ComputeJob, filter: JobFilter): boolean {
  if (filter === 'all') return true
  if (filter === 'active') return job.status === 'running' || job.status === 'queued'
  if (filter === 'succeeded') return job.status === 'succeeded'
  return job.status === 'failed' || job.status === 'cancelled' || job.status === 'interrupted'
}

function sortJobs(list: ComputeJob[]): ComputeJob[] {
  return [...list].sort((a, b) => (a.createdAt < b.createdAt ? 1 : a.createdAt > b.createdAt ? -1 : 0))
}

function upsertJob(list: ComputeJob[], next: ComputeJob): ComputeJob[] {
  return sortJobs(
    list.some((job) => job.id === next.id) ? list.map((job) => (job.id === next.id ? next : job)) : [...list, next]
  )
}

function parseTime(iso: string | null): number | null {
  if (!iso) return null
  const value = new Date(iso).getTime()
  return Number.isNaN(value) ? null : value
}

function pad2(value: number): string {
  return String(value).padStart(2, '0')
}

function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return '—'
  const total = Math.floor(ms / 1000)
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const seconds = total % 60
  return hours > 0 ? `${hours}:${pad2(minutes)}:${pad2(seconds)}` : `${minutes}:${pad2(seconds)}`
}

function jobDuration(job: ComputeJob, now: number): string {
  const started = parseTime(job.startedAt)
  if (started === null) {
    if (job.status === 'queued') {
      const created = parseTime(job.createdAt)
      return created === null ? '—' : `等待 ${formatDuration(now - created)}`
    }
    return '—'
  }
  const ended = job.finishedAt ? parseTime(job.finishedAt) : now
  if (ended === null) return '—'
  return formatDuration(ended - started)
}

function shortStamp(iso: string): string {
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return '—'
  const now = new Date()
  const sameDay =
    date.getFullYear() === now.getFullYear() && date.getMonth() === now.getMonth() && date.getDate() === now.getDate()
  const clock = `${pad2(date.getHours())}:${pad2(date.getMinutes())}`
  return sameDay ? clock : `${pad2(date.getMonth() + 1)}.${pad2(date.getDate())} ${clock}`
}

function compactChars(value: number): string {
  if (value < 1000) return String(value)
  return `${(value / 1000).toFixed(value < 10_000 ? 1 : 0)}k`
}

function artifactName(path: string): string {
  const segments = path.split(/[\\/]/)
  return segments[segments.length - 1] || path
}

function artifactGlyph(path: string): React.JSX.Element {
  const extension = path.split('.').pop()?.toLowerCase() ?? ''
  if (['png', 'jpg', 'jpeg', 'svg', 'webp', 'gif', 'pdf'].includes(extension)) return <Image size={12} />
  if (['csv', 'tsv', 'xlsx', 'xls'].includes(extension)) return <FileCsv size={12} />
  if (extension === 'py') return <FilePy size={12} />
  if (extension === 'r') return <FileRs size={12} />
  return <Files size={12} />
}

function jobCommand(job: ComputeJob, runtimes: RuntimeInfo[] | null): string {
  if (job.kind === 'r') return 'Rscript script.R'
  const python = runtimes?.find((runtime) => runtime.kind === 'python')
  return python?.command.startsWith('py -3') ? 'py -3 script.py' : 'python script.py'
}

function statusNote(job: ComputeJob): string {
  switch (job.status) {
    case 'queued':
      return '任务已进入本机队列，前一条任务结束后自动开始。'
    case 'running':
      return '进程运行中，stdout / stderr 会实时追加；执行结束后归档产物。'
    case 'succeeded':
      return '运行结束，退出码 0。产物已写入任务文件夹。'
    case 'failed':
      return `运行结束，退出码 ${job.exitCode ?? '未知'}。查看 stderr 定位原因后可重试。`
    case 'cancelled':
      return '任务被手动终止；已产生的输出仍保留在这里。'
    case 'interrupted':
      return '上次退出时任务仍在运行，已被标记为中断；可重试生成新的任务。'
  }
}

function emptyLogText(job: ComputeJob, stream: StreamTab): string {
  if (job.status === 'queued') return '任务排队中，尚未开始执行。'
  if (stream === 'stderr') return job.status === 'running' ? '暂无错误输出。' : 'stderr 为空。'
  if (job.status === 'running') return '进程已启动，等待标准输出…'
  return '这次运行没有产生 stdout 输出。'
}

/* ------------------------------------------------------------------ */
/* small view pieces                                                   */
/* ------------------------------------------------------------------ */

function RuntimeSkeleton(): React.JSX.Element {
  return (
    <article className="jobs-runtime is-loading" aria-hidden>
      <div className="jobs-runtime__top">
        <span className="skeleton jobs-skel jobs-skel--glyph" />
        <span className="skeleton jobs-skel jobs-skel--name" />
        <span className="skeleton jobs-skel jobs-skel--pill" />
      </div>
      <span className="skeleton jobs-skel jobs-skel--line" />
      <span className="skeleton jobs-skel jobs-skel--line is-short" />
    </article>
  )
}

function RuntimeCard({ kind, info }: { kind: JobKind; info: RuntimeInfo | null }): React.JSX.Element {
  const meta = KIND_META[kind]
  const available = info?.available === true
  const tone = !info ? 'unknown' : available ? 'ready' : 'missing'
  return (
    <article className={cx('jobs-runtime', `is-${tone}`)}>
      <div className="jobs-runtime__top">
        <span className={cx('jobs-runtime__glyph', `is-${kind}`)}>
          {kind === 'python' ? <FilePy size={15} weight="duotone" /> : <FileRs size={15} weight="duotone" />}
        </span>
        <span className="jobs-runtime__name">{meta.label}</span>
        <span
          className={cx('jobs-runtime__led', available ? 'is-on' : info ? 'is-off' : 'is-unknown')}
          aria-hidden
        />
        <span className={cx('jobs-runtime__state', `is-${tone}`)}>
          {!info ? '未检测' : available ? '可用' : '未安装'}
        </span>
      </div>
      <div className="jobs-runtime__body">
        <span className="jobs-runtime__version mono">{info?.version || (info ? '版本未知' : '—')}</span>
        <span className="jobs-runtime__command mono" title={info?.command || undefined}>
          {info?.command || '—'}
        </span>
      </div>
      <p className={cx('jobs-runtime__hint', !available && info && 'is-warning')} title={info?.hint || undefined}>
        {info?.hint || '点击「重新检测」读取本机命令与版本。'}
      </p>
    </article>
  )
}

function JobRow({
  job,
  now,
  selected,
  onSelect
}: {
  job: ComputeJob
  now: number
  selected: boolean
  onSelect: (id: string) => void
}): React.JSX.Element {
  const status = STATUS_META[job.status]
  return (
    <button
      type="button"
      className={cx('jobs-row', `is-${job.status}`, selected && 'is-active')}
      aria-pressed={selected}
      onClick={() => onSelect(job.id)}
      title={`${job.title} · ${KIND_META[job.kind].label} · ${status.label}`}
    >
      <span className="jobs-row__top">
        <span className={cx('jobs-row__dot', `is-${job.status}`)} aria-hidden />
        <span className={cx('jobs-row__status', `is-${job.status}`)}>{status.label}</span>
        <span className={cx('jobs-row__kind', `is-${job.kind}`)}>{KIND_META[job.kind].short}</span>
        <span className="jobs-row__stamp mono">{shortStamp(job.createdAt)}</span>
      </span>
      <span className="jobs-row__title">{job.title}</span>
      <span className="jobs-row__meta">
        <span className="mono">{jobDuration(job, now)}</span>
        <span className="jobs-row__meta-sep" aria-hidden>
          ·
        </span>
        <span>{job.artifacts.length > 0 ? `${job.artifacts.length} 个产物` : job.status === 'queued' ? '等待调度' : '无产物'}</span>
        {job.exitCode !== null ? (
          <>
            <span className="jobs-row__meta-sep" aria-hidden>
              ·
            </span>
            <span>exit {job.exitCode}</span>
          </>
        ) : null}
      </span>
    </button>
  )
}

function JobTerminal({ job }: { job: ComputeJob }): React.JSX.Element {
  const [stream, setStream] = useState<StreamTab>('stdout')
  const scrollRef = useRef<HTMLDivElement | null>(null)
  const stickRef = useRef(true)
  const [stuck, setStuck] = useState(true)

  const raw = stream === 'stdout' ? job.stdout : job.stderr
  const clipped = raw.length > LOG_VIEW_LIMIT
  const shown = clipped
    ? `… 仅显示最近 ${LOG_VIEW_LIMIT.toLocaleString()} 字符（共 ${raw.length.toLocaleString()} 字符） …\n\n${raw.slice(-LOG_VIEW_LIMIT)}`
    : raw

  useEffect(() => {
    const element = scrollRef.current
    if (element) element.scrollTop = element.scrollHeight
  }, [])

  useEffect(() => {
    if (!stickRef.current) return
    const element = scrollRef.current
    if (element) element.scrollTop = element.scrollHeight
  }, [shown, stream])

  const handleScroll = (): void => {
    const element = scrollRef.current
    if (!element) return
    const next = element.scrollHeight - element.scrollTop - element.clientHeight < 32
    if (next === stickRef.current) return
    stickRef.current = next
    setStuck(next)
  }

  const selectStream = (next: StreamTab): void => {
    setStream(next)
    stickRef.current = true
    setStuck(true)
  }

  const jumpToBottom = (): void => {
    const element = scrollRef.current
    if (element) element.scrollTop = element.scrollHeight
    stickRef.current = true
    setStuck(true)
  }

  const mode = job.status === 'running' ? 'LIVE' : job.status === 'queued' ? 'QUEUED' : 'CLOSED'

  return (
    <div className="jobs-term">
      <div className="jobs-term__bar">
        <span className="jobs-term__lights" aria-hidden>
          <i />
          <i />
          <i />
        </span>
        <div className="jobs-term__tabs" role="tablist" aria-label="输出流">
          {(['stdout', 'stderr'] as const).map((id) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={stream === id}
              className={cx('jobs-term__tab', id === 'stderr' && 'is-stderr', stream === id && 'is-active')}
              onClick={() => selectStream(id)}
            >
              {id}
              <span className="jobs-term__count mono">{compactChars((id === 'stdout' ? job.stdout : job.stderr).length)}</span>
            </button>
          ))}
        </div>
        <span className={cx('jobs-term__mode', job.status === 'running' && 'is-live')}>{mode}</span>
      </div>
      <div className="jobs-term__scroll" ref={scrollRef} onScroll={handleScroll}>
        {shown ? (
          <pre className={cx('jobs-term__log', stream === 'stderr' && 'is-stderr')}>{shown}</pre>
        ) : (
          <p className="jobs-term__empty">{emptyLogText(job, stream)}</p>
        )}
      </div>
      {!stuck ? (
        <button type="button" className="jobs-term__jump" onClick={jumpToBottom}>
          <ArrowDown size={11} weight="bold" /> 回到底部
        </button>
      ) : null}
      <div className={cx('jobs-term__foot', !stuck && 'is-hold')}>
        <span>
          {clipped
            ? `视图截断 · 共 ${raw.length.toLocaleString()} 字符`
            : `${raw.length.toLocaleString()} 字符 · ${raw ? raw.split('\n').length : 0} 行`}
        </span>
        <span>{stuck ? 'AUTO · 跟随输出' : 'HOLD · 已暂停跟随'}</span>
      </div>
    </div>
  )
}

function detailEmptyText(filter: JobFilter): { title: string; description: string } {
  switch (filter) {
    case 'active':
      return { title: '队列空闲', description: '当前没有排队或运行中的任务。左侧提交一段脚本即可开始。' }
    case 'succeeded':
      return { title: '还没有完成的任务', description: '成功结束的任务会归档在这里，连同耗时与产物。' }
    case 'failed':
      return { title: '没有失败记录', description: '失败、取消或中断的任务会出现在这个筛选下。' }
    default:
      return { title: '实验记录还是空的', description: '左侧写一段 Python 或 R 脚本，第一次运行会出现在这里。' }
  }
}

/* ------------------------------------------------------------------ */
/* page                                                                */
/* ------------------------------------------------------------------ */

export default function JobsPage(): React.JSX.Element {
  const project = useActiveProject()
  const projectId = project?.id ?? null

  const [runtimes, setRuntimes] = useState<RuntimeInfo[] | null>(null)
  const [runtimesLoading, setRuntimesLoading] = useState(true)
  const [runtimesError, setRuntimesError] = useState('')
  const [runtimesCheckedAt, setRuntimesCheckedAt] = useState<number | null>(null)
  const [pythonPath, setPythonPath] = useState('')
  const [rPath, setRPath] = useState('')
  const [savingRuntime, setSavingRuntime] = useState(false)
  const [runtimePathError, setRuntimePathError] = useState('')

  const [jobs, setJobs] = useState<ComputeJob[]>([])
  const [jobsLoading, setJobsLoading] = useState(true)
  const [loadError, setLoadError] = useState('')
  const [reloadKey, setReloadKey] = useState(0)
  const [selectedJobId, setSelectedJobId] = useState<string | null>(null)
  const [filter, setFilter] = useState<JobFilter>('all')

  const [kind, setKind] = useState<JobKind>('python')
  const [title, setTitle] = useState('')
  const [code, setCode] = useState('')
  const [templateId, setTemplateId] = useState('custom')
  const [creating, setCreating] = useState(false)
  const [createError, setCreateError] = useState('')
  const [notice, setNotice] = useState<{ tone: 'info' | 'error'; text: string } | null>(null)

  const [pendingAction, setPendingAction] = useState<{ id: string; action: PendingAction } | null>(null)
  const [clock, setClock] = useState(() => Date.now())

  const codeRef = useRef<HTMLTextAreaElement | null>(null)
  const gutterRef = useRef<HTMLDivElement | null>(null)
  const pendingCaretRef = useRef<number | null>(null)

  const pendingDeltasRef = useRef<Map<string, { stdout: string; stderr: string }>>(new Map())
  const flushTimerRef = useRef<number | null>(null)

  const loadRuntimes = useCallback(async (force = false): Promise<void> => {
    setRuntimesLoading(true)
    setRuntimesError('')
    try {
      const next = await getAPI().jobs.runtimes(force)
      setRuntimes(next)
      setRuntimesCheckedAt(Date.now())
    } catch (error) {
      setRuntimesError(readableError(error))
    } finally {
      setRuntimesLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadRuntimes()
    getAPI()
      .settings.get()
      .then((settings) => {
        setPythonPath(settings.compute?.pythonPath ?? '')
        setRPath(settings.compute?.rPath ?? '')
      })
      .catch(() => undefined)
  }, [loadRuntimes])

  const saveRuntimePaths = async (): Promise<void> => {
    setSavingRuntime(true)
    setRuntimePathError('')
    try {
      await getAPI().settings.save({ compute: { pythonPath: pythonPath.trim(), rPath: rPath.trim() } })
      await loadRuntimes(true)
    } catch (error) {
      setRuntimePathError(readableError(error))
    } finally {
      setSavingRuntime(false)
    }
  }

  useEffect(() => {
    setJobs([])
    setSelectedJobId(null)
    setFilter('all')
    setNotice(null)
    setLoadError('')
  }, [projectId])

  useEffect(() => {
    if (!projectId) {
      setJobsLoading(false)
      return
    }
    let alive = true
    setJobsLoading(true)
    setLoadError('')
    let api
    try {
      api = getAPI()
    } catch (error) {
      setLoadError(readableError(error))
      setJobsLoading(false)
      return
    }
    api.jobs
      .list(projectId)
      .then((list) => {
        if (alive) setJobs(sortJobs(list))
      })
      .catch((error) => {
        if (alive) setLoadError(readableError(error))
      })
      .finally(() => {
        if (alive) setJobsLoading(false)
      })
    return () => {
      alive = false
    }
  }, [projectId, reloadKey])

  useEffect(() => {
    if (selectedJobId && jobs.some((job) => job.id === selectedJobId)) return
    setSelectedJobId(jobs.length > 0 ? jobs[0].id : null)
  }, [jobs, selectedJobId])

  const flushDeltas = useCallback((): void => {
    flushTimerRef.current = null
    const pending = pendingDeltasRef.current
    if (pending.size === 0) return
    const updates = new Map(pending)
    pending.clear()
    setJobs((previous) =>
      previous.map((job) => {
        const chunk = updates.get(job.id)
        if (!chunk) return job
        return {
          ...job,
          stdout: chunk.stdout
            ? (job.stdout + chunk.stdout).slice(-STREAM_BUFFER_LIMIT)
            : job.stdout,
          stderr: chunk.stderr
            ? (job.stderr + chunk.stderr).slice(-STREAM_BUFFER_LIMIT)
            : job.stderr
        }
      })
    )
  }, [])

  const scheduleFlush = useCallback((): void => {
    if (flushTimerRef.current !== null) return
    flushTimerRef.current = window.setTimeout(flushDeltas, 50)
  }, [flushDeltas])

  useEffect(() => {
    if (!projectId) return
    let unsubscribe: (() => void) | null = null
    try {
      unsubscribe = getAPI().jobs.onEvent((event: JobEvent) => {
        if (event.projectId !== projectId) return
        if (event.type === 'runtimes' && event.runtimes) {
          setRuntimes(event.runtimes)
          setRuntimesCheckedAt(Date.now())
          setRuntimesError('')
          return
        }
        if (event.type === 'job' && event.job) {
          const incoming = event.job
          pendingDeltasRef.current.delete(incoming.id)
          setJobs((previous) => upsertJob(previous, incoming))
          return
        }
        if (event.type === 'delta' && event.jobId && event.stream && event.text) {
          const chunk = pendingDeltasRef.current.get(event.jobId) ?? { stdout: '', stderr: '' }
          chunk[event.stream] = (chunk[event.stream] + event.text).slice(-STREAM_BUFFER_LIMIT)
          pendingDeltasRef.current.set(event.jobId, chunk)
          scheduleFlush()
        }
      })
    } catch (error) {
      setNotice({ tone: 'error', text: `无法订阅任务事件：${readableError(error)}` })
    }
    return () => {
      if (unsubscribe) unsubscribe()
      if (flushTimerRef.current !== null) {
        window.clearTimeout(flushTimerRef.current)
        flushTimerRef.current = null
      }
      pendingDeltasRef.current.clear()
    }
  }, [projectId, scheduleFlush])

  const activeCount = useMemo(
    () => jobs.filter((job) => job.status === 'running' || job.status === 'queued').length,
    [jobs]
  )

  useEffect(() => {
    if (activeCount === 0) return
    setClock(Date.now())
    const timer = window.setInterval(() => setClock(Date.now()), 1000)
    return () => window.clearInterval(timer)
  }, [activeCount])

  useEffect(() => {
    if (!notice || notice.tone !== 'info') return
    const timer = window.setTimeout(() => setNotice(null), 6000)
    return () => window.clearTimeout(timer)
  }, [notice])

  const counts = useMemo(() => {
    let active = 0
    let succeeded = 0
    let failed = 0
    for (const job of jobs) {
      if (job.status === 'running' || job.status === 'queued') active += 1
      else if (job.status === 'succeeded') succeeded += 1
      else failed += 1
    }
    return { all: jobs.length, active, succeeded, failed }
  }, [jobs])

  const visibleJobs = useMemo(() => jobs.filter((job) => matchesFilter(job, filter)), [jobs, filter])

  const selectedJob = useMemo(
    () => (selectedJobId ? (jobs.find((job) => job.id === selectedJobId) ?? null) : null),
    [jobs, selectedJobId]
  )

  const activeRuntime = runtimes?.find((runtime) => runtime.kind === kind) ?? null
  const runtimeUnavailable = activeRuntime !== null && !activeRuntime.available
  const runtimeStateText = runtimeUnavailable
    ? '未安装'
    : activeRuntime
      ? '就绪'
      : runtimesLoading
        ? '检测中'
        : '未检测'
  const runtimeStateClass = runtimeUnavailable ? 'is-off' : activeRuntime ? 'is-on' : 'is-wait'

  const effectiveTemplate = TEMPLATES[kind].find((template) => template.id === templateId) ?? TEMPLATES[kind][0]
  const lineCount = Math.max(1, code.split('\n').length)
  const gutterLines = Math.min(lineCount, MAX_GUTTER_LINES)
  const filteredEmpty = detailEmptyText(filter)

  const syncEditorScroll = (): void => {
    if (codeRef.current && gutterRef.current) {
      gutterRef.current.scrollTop = codeRef.current.scrollTop
    }
  }

  useLayoutEffect(() => {
    const caret = pendingCaretRef.current
    if (caret === null) return
    pendingCaretRef.current = null
    const element = codeRef.current
    if (!element) return
    element.selectionStart = caret
    element.selectionEnd = caret
    syncEditorScroll()
  }, [code])

  const changeKind = (next: JobKind): void => {
    if (next === kind) return
    setKind(next)
    setCreateError('')
    if (templateId !== 'custom') {
      const template = TEMPLATES[next].find((item) => item.id === templateId)
      if (template) setCode(template.code)
    }
    window.requestAnimationFrame(() => {
      const element = codeRef.current
      if (element) {
        element.scrollTop = 0
        element.selectionStart = element.selectionEnd = 0
      }
      syncEditorScroll()
    })
  }

  const applyTemplate = (nextId: string): void => {
    if (nextId === 'custom' && templateId === 'custom') return
    setTemplateId(nextId)
    setCreateError('')
    const template = TEMPLATES[kind].find((item) => item.id === nextId)
    if (!template) return
    setCode(template.code)
    if (!title.trim() && template.title) setTitle(template.title)
    window.requestAnimationFrame(() => {
      const element = codeRef.current
      if (element) {
        element.scrollTop = 0
        element.selectionStart = element.selectionEnd = 0
      }
      syncEditorScroll()
    })
  }

  const handleCodeChange = (event: ChangeEvent<HTMLTextAreaElement>): void => {
    setCode(event.currentTarget.value)
    if (templateId !== 'custom') setTemplateId('custom')
    if (createError) setCreateError('')
  }

  const submitJob = async (): Promise<void> => {
    if (!projectId || creating) return
    if (!code.trim()) {
      setCreateError('脚本为空。先写一段代码，或从上方模板开始。')
      codeRef.current?.focus()
      return
    }
    if (runtimeUnavailable && activeRuntime) {
      setCreateError(`${KIND_META[kind].label} 运行时不可用：${activeRuntime.hint}`)
      return
    }
    setCreating(true)
    setCreateError('')
    setNotice(null)
    try {
      const job = await getAPI().jobs.create(projectId, { kind, title: title.trim(), code })
      setJobs((previous) => upsertJob(previous, job))
      setSelectedJobId(job.id)
      setCode('')
      setTitle('')
      setTemplateId('custom')
      setFilter('all')
      setNotice({ tone: 'info', text: `任务「${job.title}」已提交，本机队列会依次执行。` })
    } catch (error) {
      setCreateError(readableError(error))
    } finally {
      setCreating(false)
    }
  }

  const handleCodeKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>): void => {
    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
      event.preventDefault()
      void submitJob()
      return
    }
    if (event.key !== 'Tab' || event.ctrlKey || event.altKey || event.metaKey) return
    event.preventDefault()
    const element = event.currentTarget
    const start = element.selectionStart
    const end = element.selectionEnd
    const value = element.value
    if (event.shiftKey) {
      const before = value.slice(0, start)
      const remove = before.endsWith('  ') ? 2 : before.endsWith(' ') ? 1 : 0
      if (remove === 0) return
      setCode(`${value.slice(0, start - remove)}${value.slice(end)}`)
      if (templateId !== 'custom') setTemplateId('custom')
      pendingCaretRef.current = start - remove
      return
    }
    setCode(`${value.slice(0, start)}  ${value.slice(end)}`)
    if (templateId !== 'custom') setTemplateId('custom')
    pendingCaretRef.current = start + 2
  }

  const revealJob = async (job: ComputeJob): Promise<void> => {
    if (!projectId) return
    setPendingAction({ id: job.id, action: 'reveal' })
    try {
      await getAPI().jobs.reveal(projectId, job.id)
    } catch (error) {
      setNotice({ tone: 'error', text: `无法打开任务文件夹：${readableError(error)}` })
    } finally {
      setPendingAction(null)
    }
  }

  const cancelJob = async (job: ComputeJob): Promise<void> => {
    if (!projectId) return
    setPendingAction({ id: job.id, action: 'cancel' })
    try {
      await getAPI().jobs.cancel(projectId, job.id)
      setNotice({
        tone: 'info',
        text: job.status === 'queued' ? '已把排队中的任务移出队列。' : '已请求终止进程，等待运行器回传终态。'
      })
    } catch (error) {
      setNotice({ tone: 'error', text: `取消失败：${readableError(error)}` })
    } finally {
      setPendingAction(null)
    }
  }

  const retryJob = async (job: ComputeJob): Promise<void> => {
    if (!projectId) return
    setPendingAction({ id: job.id, action: 'retry' })
    try {
      const next = await getAPI().jobs.retry(projectId, job.id)
      setJobs((previous) => upsertJob(previous, next))
      setSelectedJobId(next.id)
      setFilter('all')
      setNotice({ tone: 'info', text: `已用相同脚本重试，新任务「${next.title}」进入队列。` })
    } catch (error) {
      setNotice({ tone: 'error', text: `重试失败：${readableError(error)}` })
    } finally {
      setPendingAction(null)
    }
  }

  const addJobToWriting = async (job: ComputeJob): Promise<void> => {
    if (!projectId) return
    setPendingAction({ id: job.id, action: 'writing' })
    try {
      const runtime = runtimes?.find((item) => item.kind === job.kind)
      const runtimeLabel = runtime?.version ? `${runtime.command} · ${runtime.version}` : ''
      await saveWritingAsset(projectId, buildComputeAsset(job, runtimeLabel))
      toast.success('已加入写作舱的「研究产物」，可在写作页插入 Methods / Results。')
    } catch (error) {
      setNotice({ tone: 'error', text: `加入写作失败：${readableError(error)}` })
    } finally {
      setPendingAction(null)
    }
  }

  const refreshAll = (): void => {
    setReloadKey((key) => key + 1)
    void loadRuntimes()
  }

  const isPending = (jobId: string, action: PendingAction): boolean =>
    pendingAction?.id === jobId && pendingAction.action === action

  const head = (
    <PageHead
      index="10"
      kicker="COMPUTE BENCH / LOCAL RUNTIMES"
      title={
        <>
          计算实验台<span className="dot">.</span>
        </>
      }
      lede="把 Python / R 脚本交给本机队列运行，实时查看输出，产物落在课题文件夹里。"
      actions={
        project ? (
          <>
            <span className={cx('jobs-head-status', activeCount > 0 && 'is-live')}>
              <span className="jobs-head-status__dot" aria-hidden />
              {activeCount > 0 ? `${activeCount} 个任务在队列` : '本机队列空闲'}
            </span>
            <Button
              variant="ghost"
              size="sm"
              icon={<ArrowClockwise size={13} />}
              loading={jobsLoading}
              onClick={refreshAll}
            >
              刷新
            </Button>
          </>
        ) : undefined
      }
    />
  )

  if (!project) {
    return (
      <div className="page jobs-page">
        {head}
        <div className="jobs-no-project">
          <EmptyState
            index="10"
            title="先选定一个课题。"
            description="任务、脚本与产物都归属课题文件夹；选定课题后再回到计算实验台。"
          />
        </div>
      </div>
    )
  }

  const cancellable = selectedJob ? selectedJob.status === 'queued' || selectedJob.status === 'running' : false
  const retryable = selectedJob
    ? selectedJob.status === 'failed' || selectedJob.status === 'cancelled' || selectedJob.status === 'interrupted'
    : false

  return (
    <div className="page jobs-page">
      {head}

      <section className="jobs-bench" aria-label="本机运行环境">
        <div className="jobs-bench__rail">
          <span className="jobs-bench__label mono">RUNTIME BENCH / 运行环境</span>
          <div className="jobs-bench__rail-right">
            {runtimesError && runtimes !== null ? (
              <span className="jobs-bench__warn mono" title={runtimesError}>
                上次检测失败
              </span>
            ) : null}
            <span className="jobs-bench__checked mono">
              {runtimesCheckedAt
                ? `检测于 ${new Date(runtimesCheckedAt).toLocaleTimeString('zh-CN', { hour12: false })}`
                : '尚未检测'}
            </span>
            <Button
              variant="ghost"
              size="sm"
              icon={<ArrowClockwise size={12} />}
              loading={runtimesLoading}
              onClick={() => void loadRuntimes(true)}
            >
              重新检测
            </Button>
          </div>
        </div>
        <div className="jobs-bench__grid">
          {runtimesLoading && runtimes === null ? (
            <>
              <RuntimeSkeleton />
              <RuntimeSkeleton />
            </>
          ) : runtimesError && runtimes === null ? (
            <div className="jobs-bench__error">
              <WarningCircle size={16} />
              <div>
                <strong>运行环境检测失败</strong>
                <span title={runtimesError}>{runtimesError}</span>
              </div>
              <Button variant="ghost" size="sm" onClick={() => void loadRuntimes()}>
                重试
              </Button>
            </div>
          ) : (
            KINDS.map((runtimeKind) => (
              <RuntimeCard
                key={runtimeKind}
                kind={runtimeKind}
                info={runtimes?.find((runtime) => runtime.kind === runtimeKind) ?? null}
              />
            ))
          )}
        </div>
        <div className="jobs-runtime-manual">
          <div className="jobs-runtime-manual__copy">
            <span className="eyebrow">MANUAL RUNTIME / 手动指定</span>
            <p>留空时从 PATH 自动检测。便携版 Python / R 可在这里直接填入解释器的绝对路径。</p>
          </div>
          <label className="jobs-runtime-manual__field">
            <span>Python</span>
            <input
              className="mono"
              value={pythonPath}
              onChange={(event) => setPythonPath(event.target.value)}
              placeholder="例如 C:\Python312\python.exe"
              spellCheck={false}
            />
          </label>
          <label className="jobs-runtime-manual__field">
            <span>Rscript</span>
            <input
              className="mono"
              value={rPath}
              onChange={(event) => setRPath(event.target.value)}
              placeholder="例如 C:\Program Files\R\R-4.4.1\bin\Rscript.exe"
              spellCheck={false}
            />
          </label>
          <div className="jobs-runtime-manual__actions">
            <Button variant="primary" size="sm" loading={savingRuntime} onClick={() => void saveRuntimePaths()}>
              保存并检测
            </Button>
            {runtimePathError ? <span className="jobs-runtime-manual__error">{runtimePathError}</span> : null}
          </div>
        </div>
      </section>

      {notice ? (
        <div className={cx('jobs-notice', `is-${notice.tone}`)} role="status">
          {notice.tone === 'error' ? <WarningCircle size={14} /> : <TerminalWindow size={14} />}
          <span>{notice.text}</span>
          <button type="button" onClick={() => setNotice(null)}>
            关闭
          </button>
        </div>
      ) : null}

      <div className="jobs-layout">
        <section className="jobs-panel jobs-compose" aria-label="新建任务">
          <header className="jobs-panel__head">
            <div>
              <span className="jobs-panel__kicker">BENCH NOTE / 新建任务</span>
              <h2 className="jobs-panel__title">实验草案</h2>
            </div>
            <span className="jobs-panel__seq" aria-hidden>
              01
            </span>
          </header>
          <div className="jobs-panel__body jobs-compose__body">
            <div className="jobs-field">
              <span className="jobs-field__label">
                RUNTIME / 运行时
                <span className={cx('jobs-switch__state', runtimeStateClass)}>{runtimeStateText}</span>
              </span>
              <div className="jobs-switch">
                <Segmented
                  value={kind}
                  onChange={changeKind}
                  options={[
                    { value: 'python', label: 'Python' },
                    { value: 'r', label: 'R' }
                  ]}
                  ariaLabel="选择运行时"
                />
              </div>
            </div>

            <label className="jobs-field">
              <span className="jobs-field__label">
                TITLE / 标题 <em>可选</em>
              </span>
              <input
                className="input"
                value={title}
                maxLength={80}
                placeholder={`${KIND_META[kind].label} 分析任务`}
                onChange={(event) => setTitle(event.currentTarget.value)}
              />
            </label>

            <div className="jobs-field">
              <div className="jobs-field__row">
                <span className="jobs-field__label">SCRIPT / 脚本</span>
                <span className="jobs-field__count mono">
                  {lineCount} 行 · {code.length.toLocaleString()} 字符
                </span>
              </div>
              <div className="jobs-editor">
                <div className="jobs-editor__bar">
                  <span className="jobs-editor__file mono">▸ {KIND_META[kind].script}</span>
                  <label className="jobs-editor__tpl">
                    <CaretDown size={10} className="jobs-editor__caret" aria-hidden />
                    <select
                      className="jobs-editor__select"
                      aria-label="插入示例模板"
                      value={templateId}
                      onChange={(event) => applyTemplate(event.currentTarget.value)}
                    >
                      {TEMPLATES[kind].map((template) => (
                        <option key={template.id} value={template.id}>
                          {template.label}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
                <div className="jobs-editor__body">
                  <div className="jobs-editor__gutter" ref={gutterRef} aria-hidden>
                    {Array.from({ length: gutterLines }, (_, index) => (
                      <span key={index}>{index + 1}</span>
                    ))}
                    {gutterLines < lineCount ? <span>⋮</span> : null}
                  </div>
                  <textarea
                    ref={codeRef}
                    className="jobs-editor__code"
                    value={code}
                    wrap="off"
                    spellCheck={false}
                    autoCapitalize="off"
                    autoCorrect="off"
                    maxLength={500_000}
                    aria-label={`${KIND_META[kind].label} 脚本`}
                    placeholder={'# 在这里写脚本…\n# 也可以从上方模板开始，Tab 插入两空格。'}
                    onChange={handleCodeChange}
                    onKeyDown={handleCodeKeyDown}
                    onScroll={syncEditorScroll}
                  />
                </div>
                <div className="jobs-editor__foot">
                  <span className="mono">UTF-8 · LF</span>
                  <span className="mono" title={effectiveTemplate.hint}>
                    {effectiveTemplate.hint}
                  </span>
                </div>
              </div>
            </div>

            {createError ? (
              <p className="jobs-form-error" role="alert">
                <WarningCircle size={13} />
                {createError}
              </p>
            ) : null}

            <Button
              variant="primary"
              block
              icon={<Play size={13} weight="fill" />}
              loading={creating}
              disabled={runtimeUnavailable}
              onClick={() => void submitJob()}
            >
              {runtimeUnavailable ? '运行时不可用' : '提交任务'}
            </Button>
            <p className="jobs-compose__hint">
              本机运行 · 按 <kbd>Ctrl</kbd> + <kbd>Enter</kbd> 提交
            </p>
          </div>
        </section>

        <section className="jobs-panel jobs-queue" aria-label="任务列表">
          <header className="jobs-panel__head">
            <div>
              <span className="jobs-panel__kicker">RUN LOG / 任务队列</span>
              <h2 className="jobs-panel__title">
                运行记录 <small>{counts.all}</small>
              </h2>
            </div>
            <span
              className={cx('jobs-queue__pulse', activeCount > 0 && 'is-live')}
              aria-label={activeCount > 0 ? `队列中有 ${activeCount} 个活动任务` : '队列空闲'}
            >
              <i aria-hidden />
              {activeCount > 0 ? `${activeCount} ACTIVE` : 'IDLE'}
            </span>
          </header>

          <div className="jobs-filters" role="group" aria-label="筛选任务">
            {FILTERS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={cx('jobs-filter', filter === item.id && 'is-active')}
                aria-pressed={filter === item.id}
                onClick={() => setFilter(item.id)}
              >
                {item.label}
                <span className="jobs-filter__count">{counts[item.id]}</span>
              </button>
            ))}
          </div>

          <div className="jobs-queue__body">
            {jobsLoading ? (
              <div className="jobs-queue__loading" aria-hidden>
                {[0, 1, 2, 3, 4].map((index) => (
                  <div className="jobs-row-skeleton" key={index}>
                    <span className="skeleton" />
                    <span className="skeleton" />
                    <span className="skeleton" />
                  </div>
                ))}
              </div>
            ) : loadError ? (
              <div className="jobs-panel__error">
                <WarningCircle size={18} />
                <p>{loadError}</p>
                <Button variant="ghost" size="sm" onClick={() => setReloadKey((key) => key + 1)}>
                  重新载入
                </Button>
              </div>
            ) : visibleJobs.length === 0 ? (
              <div className="jobs-panel__empty">
                <Flask size={24} weight="light" />
                <h3>{filteredEmpty.title}</h3>
                <p>{filteredEmpty.description}</p>
              </div>
            ) : (
              <div className="jobs-queue__list">
                {visibleJobs.map((job) => (
                  <JobRow
                    key={job.id}
                    job={job}
                    now={clock}
                    selected={selectedJobId === job.id}
                    onSelect={setSelectedJobId}
                  />
                ))}
              </div>
            )}
          </div>

          <footer className="jobs-queue__foot">
            <span>
              {visibleJobs.length} / {counts.all} 条记录
            </span>
            <span>串行队列 · 一次一个任务</span>
          </footer>
        </section>

        <section className="jobs-panel jobs-detail" aria-label="任务详情">
          {selectedJob ? (
            <>
              <header className="jobs-detail__head">
                <div className="jobs-detail__kicker">
                  <span className={cx('jobs-badge', `is-${selectedJob.status}`)}>
                    <span className="jobs-badge__dot" aria-hidden />
                    {STATUS_META[selectedJob.status].code} · {STATUS_META[selectedJob.status].label}
                  </span>
                  <span className="jobs-detail__kind mono">
                    {KIND_META[selectedJob.kind].label} / {KIND_META[selectedJob.kind].script}
                  </span>
                </div>
                <h2 className="jobs-detail__title" title={selectedJob.title}>
                  {selectedJob.title}
                </h2>
                <div className="jobs-detail__actions">
                  {cancellable ? (
                    <Button
                      variant="danger"
                      size="sm"
                      icon={<Stop size={12} weight="fill" />}
                      loading={isPending(selectedJob.id, 'cancel')}
                      onClick={() => void cancelJob(selectedJob)}
                    >
                      {selectedJob.status === 'queued' ? '移出队列' : '终止进程'}
                    </Button>
                  ) : null}
                  {retryable ? (
                    <Button
                      variant="primary"
                      size="sm"
                      icon={<Play size={12} weight="fill" />}
                      loading={isPending(selectedJob.id, 'retry')}
                      onClick={() => void retryJob(selectedJob)}
                    >
                      重试任务
                    </Button>
                  ) : null}
                  <Button
                    variant="ghost"
                    size="sm"
                    icon={<Notebook size={13} />}
                    loading={isPending(selectedJob.id, 'writing')}
                    disabled={selectedJob.status !== 'succeeded' && selectedJob.status !== 'failed'}
                    onClick={() => void addJobToWriting(selectedJob)}
                  >
                    加入写作
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    icon={<FolderOpen size={13} />}
                    disabled={!selectedJob.startedAt}
                    loading={isPending(selectedJob.id, 'reveal')}
                    onClick={() => void revealJob(selectedJob)}
                  >
                    任务文件夹
                  </Button>
                </div>
              </header>

              <div className="jobs-detail__meta">
                <div className="jobs-meta">
                  <span className="jobs-meta__label">COMMAND</span>
                  <code title={jobCommand(selectedJob, runtimes)}>{jobCommand(selectedJob, runtimes)}</code>
                </div>
                <div className="jobs-meta">
                  <span className="jobs-meta__label">RUN DIR</span>
                  <code title="课题文件夹 / compute / 任务编号">课题文件夹 / compute / {selectedJob.id.slice(0, 8)}…</code>
                </div>
                <div className="jobs-meta">
                  <span className="jobs-meta__label">TIMELINE</span>
                  <span className="jobs-meta__value">
                    创建 {formatDate(selectedJob.createdAt, true)}
                    <br />
                    开始 {selectedJob.startedAt ? formatDate(selectedJob.startedAt, true) : '—'} · 结束{' '}
                    {selectedJob.finishedAt ? formatDate(selectedJob.finishedAt, true) : '—'}
                  </span>
                </div>
                <div className="jobs-meta">
                  <span className="jobs-meta__label">DURATION / EXIT</span>
                  <span className="jobs-meta__value">
                    {jobDuration(selectedJob, clock)} · exit {selectedJob.exitCode === null ? '—' : selectedJob.exitCode}
                  </span>
                </div>
              </div>

              <p className={cx('jobs-detail__note', `is-${selectedJob.status}`)}>{statusNote(selectedJob)}</p>

              <JobTerminal key={selectedJob.id} job={selectedJob} />

              <div className="jobs-artifacts">
                <div className="jobs-artifacts__head">
                  <span className="eyebrow">ARTIFACTS / 产物</span>
                  <span className="jobs-artifacts__count mono">
                    {String(selectedJob.artifacts.length).padStart(2, '0')}
                  </span>
                </div>
                {selectedJob.artifacts.length > 0 ? (
                  <div className="jobs-artifacts__list">
                    {selectedJob.artifacts.map((artifact) => (
                      <button
                        key={artifact}
                        type="button"
                        className="jobs-artifact"
                        title={`打开任务文件夹，查看 ${artifactName(artifact)}`}
                        onClick={() => void revealJob(selectedJob)}
                      >
                        {artifactGlyph(artifact)}
                        <span>{artifactName(artifact)}</span>
                      </button>
                    ))}
                  </div>
                ) : (
                  <p className="jobs-artifacts__empty">
                    {selectedJob.status === 'running'
                      ? '运行结束后归档产物；中间文件已写入任务文件夹。'
                      : '没有登记产物。图表、数据文件会列在这里。'}
                  </p>
                )}
              </div>
            </>
          ) : (
            <>
              <header className="jobs-panel__head">
                <div>
                  <span className="jobs-panel__kicker">INSPECTOR / 任务详情</span>
                  <h2 className="jobs-panel__title">尚未选择</h2>
                </div>
                <span className="jobs-panel__seq" aria-hidden>
                  03
                </span>
              </header>
              <div className="jobs-panel__empty">
                <TerminalWindow size={26} weight="light" />
                <h3>选择一条任务</h3>
                <p>这里会展开命令、运行目录、stdout / stderr 与产物列表。</p>
              </div>
            </>
          )}
        </section>
      </div>

      <div className="jobs-footnote">
        <TerminalWindow size={11} />
        <span>任务在本机以当前用户身份运行，脚本可读写任务文件夹。提交前请确认代码来源可信。</span>
      </div>
    </div>
  )
}

import { useEffect, useRef, useState } from 'react'
import {
  ArrowSquareOut,
  BookOpen,
  Database,
  FileText,
  GraduationCap,
  Keyboard,
  LockKey,
  NotePencil,
  Sparkle,
  X
} from '@phosphor-icons/react'
import { useAppStore } from '@/store/app'
import { FREE_LIBRARIES } from '@shared/sources'
import { getAPI } from '@/lib/api'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { LogoMark } from '@/components/brand/Logo'
import { openCampus } from './Sidebar'

const TOPICS = [
  { id: 'start', label: '第一次使用', icon: <BookOpen size={13} /> },
  { id: 'ai', label: 'AI 引擎', icon: <Sparkle size={13} /> },
  { id: 'sources', label: '免费文献源', icon: <FileText size={13} /> },
  { id: 'campus', label: '校园与知网', icon: <GraduationCap size={13} /> },
  { id: 'data', label: '数据与统计', icon: <Database size={13} /> },
  { id: 'writing', label: '写作与进化', icon: <NotePencil size={13} /> },
  { id: 'shortcuts', label: '快捷键', icon: <Keyboard size={13} /> },
  { id: 'privacy', label: '数据与隐私', icon: <LockKey size={13} /> }
]

export function HelpDrawer(): React.JSX.Element | null {
  const open = useAppStore((s) => s.helpOpen)
  const topic = useAppStore((s) => s.helpTopic)
  const setOpen = useAppStore((s) => s.setHelpOpen)
  const setPage = useAppStore((s) => s.setPage)
  const [active, setActive] = useState(topic)
  const bodyRef = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    if (!open) return
    setActive(topic)
    const timer = window.setTimeout(() => {
      const section = bodyRef.current?.querySelector(`#help-${topic}`)
      section?.scrollIntoView({ behavior: 'smooth', block: 'start' })
    }, 80)
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') setOpen(false)
    }
    window.addEventListener('keydown', onKey)
    return () => {
      window.clearTimeout(timer)
      window.removeEventListener('keydown', onKey)
    }
  }, [open, topic, setOpen])

  if (!open) return null

  const go = (id: string): void => {
    setActive(id)
    const section = bodyRef.current?.querySelector(`#help-${id}`)
    section?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }

  const openUrl = (url: string): void => {
    void getAPI().app.openExternal(url).catch(() => toast.error('无法打开链接。'))
  }

  return (
    <>
      <div className="drawer-overlay" onMouseDown={() => setOpen(false)} />
      <aside className="drawer" role="dialog" aria-modal="true" aria-labelledby="help-title">
        <div className="drawer__head">
          <div>
            <div className="eyebrow" style={{ marginBottom: 8 }}>FIELD MANUAL · 使用手册</div>
            <h2 id="help-title" className="section-title">把研究过程，走成一条可回看的航线。</h2>
            <p className="hint" style={{ marginTop: 8, maxWidth: 400 }}>
              从这里了解每个模块怎么用、数据去了哪里，以及发生问题时先检查什么。
            </p>
          </div>
          <button type="button" className="modal__close" aria-label="关闭指南" onClick={() => setOpen(false)}>
            <X size={18} />
          </button>
        </div>
        <div className="drawer__body" ref={bodyRef}>
          <div className="drawer__nav">
            {TOPICS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={`chip ${active === item.id ? 'is-active' : ''}`}
                onClick={() => go(item.id)}
              >
                {item.icon}
                {item.label}
              </button>
            ))}
          </div>

          <section className="help-section" id="help-start">
            <div className="eyebrow" style={{ marginBottom: 6 }}>01 / START</div>
            <h3>第一次使用：先跑通一条最小航线</h3>
            <p>建议先完成引导，再按「文献 → 方案 → 数据 → 图表 → 写作」的顺序体验一次。也可以载入演示课题直接查看一个已有的工作区。</p>
            <ol className="help-steps">
              <li><b>连接 AI 引擎。</b> 在设置或引导中填入模型服务商的 API Key；DeepSeek 默认地址为 <span className="code">https://api.deepseek.com</span>。</li>
              <li><b>建一个课题。</b> 写清研究问题；它是所有 AI 产物的上下文约束。</li>
              <li><b>检索与入库。</b> 在文献雷达用免费源检索，勾选后收入文献库；也可从知网导出 RIS 再导入。</li>
              <li><b>让每个产物落地。</b> 生成综述、方案、统计和图表后，它们会自动进入项目知识库，写作时可直接调用。</li>
              <li><b>写作与导出。</b> 在写作舱逐节起草或润色，检查引文后导出 Word/Markdown。</li>
            </ol>
            <p style={{ marginTop: 12 }}>右上角的 <b>命令与跳转</b>（Ctrl K）可以在任何页面切换模块或触发动作。</p>
          </section>

          <section className="help-section" id="help-ai">
            <div className="eyebrow" style={{ marginBottom: 6 }}>02 / AI ENGINE</div>
            <h3>AI 引擎：它做什么，不做什么</h3>
            <p>SciArk 把不同任务分给不同的研究角色：文献侦察员、综述编纂员、方法学家、数据分析师、图表编辑、学术编辑、审稿人和知识馆员。每次生成都会显示当前角色。</p>
            <h4>配置与测试</h4>
            <ul>
              <li>支持 DeepSeek 和任意 OpenAI 兼容接口。Base URL 需包含到 <span className="code">/v1</span> 或由系统补全 <span className="code">/chat/completions</span>。</li>
              <li>设置页提供“测试连接”。成功只代表网络和鉴权可用，不代表输出一定正确。</li>
              <li>API Key 使用 Windows 系统加密存储（DPAPI）保存在本机；不经过 SciArk 的服务器。</li>
            </ul>
            <h4>使用边界</h4>
            <ul>
              <li>AI 只应依据你提供的文献、数据和文字作答。仍必须逐条核对引文、数字与统计判断。</li>
              <li>不会自动访问付费全文，也不会绕过学校订阅；它只解释你合法取得的材料。</li>
              <li>遇到 401/402/429 等错误，界面保留输入并给出可操作说明。</li>
            </ul>
            <Button size="sm" variant="ghost" icon={<Sparkle size={13} />} onClick={() => { setPage('settings'); setOpen(false) }}>
              打开 AI 设置
            </Button>
          </section>

          <section className="help-section" id="help-sources">
            <div className="eyebrow" style={{ marginBottom: 6 }}>03 / OPEN SOURCES</div>
            <h3>默认使用免费的开放来源</h3>
            <p>检索聚合覆盖 Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ；Semantic Scholar 可选用。免费只代表能检索到题录，全文是否开放取决于具体论文和来源。</p>
            <div className="source-mini-list">
              {[
                ['arXiv', '数理/计算机预印本全文'],
                ['Europe PMC', '生命科学题录与开放全文'],
                ['PubMed', '生物医学题录与 PMC 链接'],
                ['Crossref', '跨学科 DOI 题录'],
                ['DOAJ', '开放获取期刊'],
                ['OpenAlex', '开放学术图谱']
              ].map(([name, desc]) => (
                <div key={name} className="source-mini">
                  <b>{name}</b>
                  <span>{desc}</span>
                </div>
              ))}
            </div>
            <p style={{ marginTop: 10 }}>找不到合法全文时，可通过学校订阅、作者主页、机构库或 Unpaywall 寻找。SciArk 不会代你绕过付费墙。</p>
            <h4>开放资源导航</h4>
            <p>下列入口可在系统浏览器中打开。标记“校园订阅”的来源需要你自己的学校账号或机构网络。</p>
            <div className="free-lib-grid">
              {FREE_LIBRARIES.map((library) => (
                <button
                  key={library.name}
                  type="button"
                  className="free-lib-card"
                  onClick={() => openUrl(library.url)}
                >
                  <span className="free-lib-card__top">
                    <b>{library.name}</b>
                    <span className={library.access === 'free' ? 'free-lib-access is-free' : library.access === 'search-free' ? 'free-lib-access is-search' : 'free-lib-access is-school'}>
                      {library.access === 'free' ? '全文开放' : library.access === 'search-free' ? '搜索免费' : '校园订阅'}
                    </span>
                  </span>
                  <span>{library.description}</span>
                  <ArrowSquareOut size={10} />
                </button>
              ))}
            </div>
            <Button size="sm" variant="ghost" icon={<ArrowSquareOut size={13} />} onClick={() => openUrl('https://unpaywall.org/')}>
              Unpaywall
            </Button>
          </section>

          <section className="help-section" id="help-campus">
            <div className="eyebrow" style={{ marginBottom: 6 }}>04 / CAMPUS ACCESS</div>
            <h3>校园通道：使用自己的学校订阅</h3>
            <p>SciArk 内置一个独立、隔离的校园浏览窗口。你用自己的账号登录青岛科技大学 VPN，再从门户进入知网等已购数据库。应用不保存你的学校账号，也不绕过访问控制。</p>
            <ol className="help-steps">
              <li>点击“校园通道”，在登录页输入学校统一身份认证账号。</li>
              <li>登录成功后，从 VPN 门户进入中国知网（CNKI）或其他数据库。</li>
              <li>检索并勾选需要的文献，使用知网的“导出/参考文献”功能导出为 <b>RIS</b> 或 <b>EndNote</b>。</li>
              <li>回到 SciArk 文献雷达，点“导入题录”，粘贴或选择刚刚的文件。</li>
            </ol>
            <p>若门户没有自动打开知网，请在浏览窗口内从学校数据库导航进入。直接访问 cnki.net 可能仍受学校认证限制。</p>
            <Button size="sm" icon={<GraduationCap size={14} />} onClick={openCampus}>
              打开校园通道
            </Button>
          </section>

          <section className="help-section" id="help-data">
            <div className="eyebrow" style={{ marginBottom: 6 }}>05 / DATA &amp; STATS</div>
            <h3>数据与统计：解释建立在计算之上</h3>
            <p>支持 CSV/TSV/XLSX。导入后先看“数据剖面”的缺失、唯一值和类型，再进行清洗。所有清洗都会生成新版本，不改动原始文件。</p>
            <ul>
              <li>分组比较默认使用 Welch t 检验（两组）或单因素方差分析（多组），不假设方差齐性。</li>
              <li>相关分析可选择 Pearson 或 Spearman；回归为普通最小二乘，并给出系数、标准误与 p 值。</li>
              <li>p &lt; .05 不等同于重要，也不代表因果；样本量小、缺失和多重比较都要在方法中说明。</li>
              <li>AI 只解释已经计算出的统计量，不会替代正式统计软件做模型诊断。</li>
            </ul>
            <Button size="sm" variant="ghost" onClick={() => { setPage('data'); setOpen(false) }}>前往数据工作台</Button>
          </section>

          <section className="help-section" id="help-writing">
            <div className="eyebrow" style={{ marginBottom: 6 }}>06 / WRITING &amp; EVOLUTION</div>
            <h3>写作、模板与本地进化</h3>
            <p>写作舱的每次 AI 生成或润色都会再过一遍 <b>humanizer-zh</b> 文体编辑：检查空泛铺垫、假对比、三段式排比和作者声音，并用数字、引文、URL 保真校验防止改写丢失事实。</p>
            <h4>论文模板</h4>
            <ol className="help-steps">
              <li>在写作舱点击“模板”，导入 <b>.docx / .tex / .typ / .md</b>。</li>
              <li>SciArk 读取标题层级、章节和图表位。Word 只提取结构，不保留原始排版。</li>
              <li>应用时可由 Agent 识别章节用途、项目材料与可用图表，生成结构规划；无 AI 时使用规则规划。</li>
              <li>严格结构：章节数量、顺序与标题只取自模板，不追加模板外章节；未匹配旧正文保存在应用前快照中。</li>
              <li>规划会绑定到文稿。选择章节点击“从项目起草本节”时，Agent 按模板的章节功能、顺序和图表位写作。</li>
              <li>“插入图表位”会把带图注和数据来源的占位块放进对应章节；正式图片与统计仍需你核对。</li>
            </ol>
            <h4>经验与进化</h4>
            <p>采纳一条经过检查的 AI 建议后，SciArk 会把可复用的表达经验写到本机 <span className="code">skills/sciark-&lt;agent&gt;/SKILL.md</span>。下次编辑会自动带入经验上下文；你可以在“协作台 → 经验与进化”查看、打开目录或清空。丢弃建议不会进入正面规则。</p>
            <p>humanizer-zh 用于改善表达与作者声音，不保证通过任何 AI 检测器；事实、引文、统计与研究判断始终由你核对。</p>
            <Button size="sm" variant="ghost" onClick={() => { setPage('writing'); setOpen(false) }}>前往写作舱</Button>
            <Button size="sm" variant="ghost" onClick={() => { setPage('agents'); setOpen(false) }}>查看经验与进化</Button>
          </section>

          <section className="help-section" id="help-shortcuts">
            <div className="eyebrow" style={{ marginBottom: 6 }}>07 / SHORTCUTS</div>
            <h3>快捷键</h3>
            <div className="shortcut-list">
              <div>命令面板</div><div><span className="kbd">Ctrl</span> <span className="kbd">K</span></div>
              <div>新建研究课题</div><div><span className="kbd">Ctrl</span> <span className="kbd">N</span></div>
              <div>帮助与指南</div><div><span className="kbd">F1</span></div>
              <div>搜索文献（在输入框内）</div><div><span className="kbd">Enter</span></div>
              <div>关闭弹窗 / 停止浏览</div><div><span className="kbd">Esc</span></div>
              <div>保存文稿</div><div><span className="kbd">Ctrl</span> <span className="kbd">S</span></div>
            </div>
          </section>

          <section className="help-section" id="help-privacy">
            <div className="eyebrow" style={{ marginBottom: 6 }}>08 / PRIVACY</div>
            <h3>你的数据在哪里</h3>
            <p>项目、文献、数据、文稿和设置都保存在本机的 SQLite 数据库与用户数据目录中，不经过 SciArk 服务器。只有你主动调用的模型 API 会收到本次请求所需的上下文。</p>
            <ul>
              <li>API Key 由操作系统凭据能力加密；导出备份时不包含明文 Key。</li>
              <li>文献检索会直接向开放来源发送检索词；请避免在检索词中填入未公开的敏感信息。</li>
              <li>删除课题会级联删除其文献、数据、图表、文稿与活动记录，操作前请确认。</li>
            </ul>
            <div className="panel panel--flat" style={{ padding: 12, marginTop: 10, display: 'flex', gap: 10, alignItems: 'center' }}>
              <LogoMark size={28} />
              <div className="text-xs muted">数据目录可在设置中打开。重要研究请在系统层面另做备份。</div>
            </div>
          </section>

          <div style={{ display: 'flex', gap: 8, marginTop: 24 }}>
            <Button variant="primary" onClick={() => { setOpen(false) }}>继续研究</Button>
            <Button variant="ghost" onClick={() => { setPage('settings'); setOpen(false) }}>打开设置</Button>
          </div>
        </div>
      </aside>
    </>
  )
}

import type { ComputeJob } from '@shared/jobs'
import type { Molecule, QuantumJobSummary } from '@shared/molecule'
import type { Note } from '@shared/types'
import { getAPI } from './api'

export type WritingAssetKind = 'compute' | 'molecule'

export interface WritingAssetSeed {
  kind: WritingAssetKind
  title: string
  content: string
}

function clip(text: string, limit: number): string {
  const value = text.trim()
  if (value.length <= limit) return value
  return `${value.slice(0, limit)}\n…（已截断，完整内容见课题文件夹）`
}

/**
 * 把计算任务输出整理成可直接插入「方法 / 结果」的 Markdown。
 * 不使用模型改写，确保数字、路径和退出码保持原样。
 */
export function buildComputeAsset(job: ComputeJob, runtimeLabel = ''): WritingAssetSeed {
  const status = job.status === 'succeeded' ? '成功完成' : `状态为 ${job.status}`
  const lines = [
    `## 计算实验：${job.title}`,
    '',
    '### 方法',
    `本研究使用 SciArk 本地计算任务中心运行 ${job.kind === 'r' ? 'R' : 'Python'} 脚本${runtimeLabel ? `（${runtimeLabel}）` : ''}，任务编号 \`${job.id}\`，${status}${job.exitCode !== null ? `，退出码 ${job.exitCode}` : ''}。脚本与运行产物保存在课题文件夹的 \`compute/${job.id}\` 目录中。`,
    '',
    '### 运行记录',
    `- 创建：${job.createdAt}`,
    `- 开始：${job.startedAt ?? '—'}`,
    `- 结束：${job.finishedAt ?? '—'}`,
    job.artifacts.length ? `- 产物：${job.artifacts.map((item) => `\`${item}\``).join('、')}` : '- 产物：无',
    '',
    '### 输出摘要',
    '```text',
    clip(job.stdout || '（无标准输出）', 6000),
    '```'
  ]
  if (job.stderr.trim()) {
    lines.push('', '### 标准错误', '```text', clip(job.stderr, 3000), '```')
  }
  lines.push('', '_由 SciArk 计算任务生成；插入论文前请核对运行时版本与统计口径。_')
  return { kind: 'compute', title: `计算实验 · ${job.title}`, content: lines.join('\n') }
}

export interface MoleculeAssetInput {
  molecule: Molecule
  formula: string
  weight: number
  jobType: string
  method: string
  basis: string
  solvent?: string
  inputText: string
  result?: QuantumJobSummary | null
  cubeName?: string
  surfaceKind?: string
  isoValue?: number
}

/** 把当前分子、计算输入与结果整理成方法段 + 图注建议。 */
export function buildMoleculeAsset(input: MoleculeAssetInput): WritingAssetSeed {
  const lines = [
    `## 分子建模：${input.molecule.name}`,
    '',
    '### 方法',
    `采用 ${input.method}/${input.basis} 对 ${input.molecule.name}（${input.formula}，相对分子质量 ${input.weight.toFixed(2)}）进行${input.jobType}计算${input.solvent ? `，溶剂环境为 ${input.solvent}` : ''}。初始三维结构由 SciArk 分子工作台构建${input.molecule.metadata?.smiles ? `（SMILES：\`${String(input.molecule.metadata.smiles)}\`）` : ''}，坐标为可视化预览构型，量化结果以实际计算日志为准。`,
    '',
    '### 结构信息',
    `- 原子数：${input.molecule.atoms.length}`,
    `- 化学键：${input.molecule.bonds.length}`,
    `- 总电荷：${input.molecule.charge}`,
    `- 自旋多重度：${input.molecule.multiplicity}`
  ]
  if (input.result) {
    const result = input.result
    lines.push(
      '',
      '### 结果摘要',
      `- 正常终止：${result.normalTermination ? '是' : '否'}`,
      `- SCF 收敛：${result.scfConverged ? '是' : '否'}`,
      result.energies.length ? `- 电子能量：${result.energies.map((value) => value.toFixed(6)).join(' / ')} Hartree` : '',
      result.homo !== undefined ? `- HOMO：${result.homo.toFixed(3)} eV` : '',
      result.lumo !== undefined ? `- LUMO：${result.lumo.toFixed(3)} eV` : '',
      result.gap !== undefined ? `- HOMO-LUMO gap：${result.gap.toFixed(3)} eV` : '',
      result.dipole !== undefined ? `- 偶极矩：${result.dipole.toFixed(3)} Debye` : '',
      result.frequencies.length ? `- 振动频率：${result.frequencies.slice(0, 12).map((value) => value.toFixed(1)).join('、')} cm⁻¹` : ''
    )
  }
  if (input.cubeName) {
    lines.push(
      '',
      '### 量子表面',
      `导入的 cube 文件为 \`${input.cubeName}\`，表面类型 ${input.surfaceKind ?? 'orbital'}，等值面 ${input.isoValue?.toFixed(3) ?? '—'} a.u.。色尺与单位以工作台显示为准。`,
      `> 图注建议：${input.molecule.name} 的 ${input.surfaceKind === 'esp' ? '静电势着色表面' : input.surfaceKind === 'density' ? '电子密度等值面' : '前线轨道等值面'}（${input.method}/${input.basis}，iso = ${input.isoValue?.toFixed(3) ?? '—'} a.u.）。`
    )
  }
  lines.push('', '### 计算输入', '```text', clip(input.inputText, 5000), '```', '', '_由 SciArk 分子工作台生成；手性、构象与能量需另做构象搜索/优化确认。_')
  return { kind: 'molecule', title: `分子建模 · ${input.molecule.name}`, content: lines.filter(Boolean).join('\n') }
}

export async function saveWritingAsset(projectId: string, asset: WritingAssetSeed): Promise<Note> {
  const stamp = new Date().toISOString()
  const note: Note = {
    id: crypto.randomUUID(),
    projectId,
    title: asset.title,
    content: asset.content,
    tags: ['writing-asset', asset.kind === 'compute' ? '计算任务' : '分子建模'],
    sourceType: 'note',
    sourceId: null,
    createdAt: stamp,
    updatedAt: stamp
  }
  return getAPI().notes.save(projectId, note)
}

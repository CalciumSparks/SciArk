import { ArrowSquareOut, CheckCircle, GraduationCap, Warning } from '@phosphor-icons/react'
import {
  CAMPUS_CATEGORY_LABEL,
  CAMPUS_DATABASES,
  type CampusDatabaseCategory
} from '@shared/sources'
import { CAMPUS_DATABASE_PLATFORMS } from '@shared/campusRegistry'
import { readableError } from '@/lib/api'
import { campusSearchEntryUrl } from '@shared/campusSearch'
import { useAppStore } from '@/store/app'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { cx } from '@/lib/format'
import './campus-databases.css'

const CATEGORIES: CampusDatabaseCategory[] = ['foreign', 'chinese', 'trial']

export function CampusDatabases({ onPickSchool }: { onPickSchool?: () => void }): React.JSX.Element {
  const settings = useAppStore((s) => s.settings)!
  const setPage = useAppStore((s) => s.setPage)
  const school = settings.campus.school
  const entryCount = school ? Object.keys(school.entries).length : 0

  const pickSchool = (): void => {
    if (onPickSchool) onPickSchool()
    else setPage('settings')
  }

  const open = (url: string, name: string): void => {
    try {
      if (!url.trim()) {
        toast.info(
          school
            ? `${name} 没有独立入口。请先在校园窗口打开学校数据库门户，再从这里进入。`
            : `${name} 没有独立入口。请先在「设置 → 校园通道」选择学校，再从门户进入。`
        )
        return
      }
      void window.sciark.campus.open(url.trim()).catch((error: unknown) => {
        toast.error(`${name} 打开失败：${readableError(error)}`)
      })
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  return (
    <section className="campus-databases" aria-label="校园数据库目录">
      <div className="campus-databases__head">
        <div>
          <span className="eyebrow">LICENSED CHANNELS / 学校订阅</span>
          <h4>从校园通道直达数据库</h4>
          <p>先登录学校 WebVPN，再点开条目。能否下载全文取决于学校订阅与数据库许可，SciArk 不绕过访问控制。</p>
        </div>
        <GraduationCap size={22} weight="duotone" />
      </div>

      <div className={cx('campus-databases__school', school ? 'is-picked' : 'is-empty')}>
        <div className="campus-databases__school-main">
          {school ? <CheckCircle size={13} weight="fill" /> : <Warning size={13} />}
          {school ? (
            <p>
              <b>当前学校：{school.name}</b>
              <span> · {entryCount > 0 ? '入口由学校 WebVPN 自动生成' : '暂无预置入口，请从学校门户进入'}</span>
            </p>
          ) : (
            <p>
              <b>尚未选择学校</b>
              <span>，前往设置选择学校</span>
            </p>
          )}
        </div>
        {school ? (
          <span className="campus-databases__school-meta mono">{entryCount} 个预置入口</span>
        ) : (
          <Button size="sm" variant="ghost" onClick={pickSchool}>
            前往设置选择学校
          </Button>
        )}
      </div>

      <div className="campus-databases__grid">
        {CATEGORIES.map((category) => {
          const items = CAMPUS_DATABASES.filter((item) => item.category === category)
          return (
            <div key={category} className={`campus-db-column is-${category}`}>
              <div className="campus-db-column__title">
                <span>DATABASE</span>
                <b>{CAMPUS_CATEGORY_LABEL[category]}</b>
                <em className="mono">{String(items.length).padStart(2, '0')}</em>
              </div>
              <ul>
                {items.map((item) => {
                  const index = CAMPUS_DATABASES.indexOf(item)
                  const platformId = CAMPUS_DATABASE_PLATFORMS[index] ?? null
                  const derived = school && platformId ? school.entries[platformId] : ''
                  const entry = derived || campusSearchEntryUrl(`campus-db-${index + 1}`) || item.url
                  return (
                    <li key={item.name}>
                      <button type="button" onClick={() => open(entry, item.name)} title={item.note || entry}>
                        <span>{item.name}</span>
                        <ArrowSquareOut size={12} />
                      </button>
                    </li>
                  )
                })}
              </ul>
            </div>
          )
        })}
      </div>
      <p className="campus-databases__foot">
        入口优先使用学校 WebVPN 的预置地址，否则为数据库公共检索入口；能否访问取决于学校订阅与数据库许可。
      </p>
    </section>
  )
}

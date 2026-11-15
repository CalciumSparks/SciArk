import { ArrowSquareOut, GraduationCap } from '@phosphor-icons/react'
import {
  CAMPUS_CATEGORY_LABEL,
  CAMPUS_DATABASES,
  type CampusDatabaseCategory
} from '@shared/sources'
import { readableError } from '@/lib/api'
import { campusSearchEntryUrl } from '@shared/campusSearch'
import { toast } from '@/store/toast'
import './campus-databases.css'

const CATEGORIES: CampusDatabaseCategory[] = ['foreign', 'chinese', 'trial']

export function CampusDatabases(): React.JSX.Element {
  const open = (url: string, name: string): void => {
    try {
      if (!url.trim()) {
        toast.info(`${name} 没有独立入口。请先在「设置 → 校园通道」填写学校门户，再从门户进入。`)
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
                  const entry =
                    item.searchUrl && !/\{q\}/i.test(item.searchUrl)
                      ? campusSearchEntryUrl(`campus-db-${index + 1}`) || item.searchUrl
                      : item.url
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
        未给独立入口的资源会先提示你填写学校门户，再请从门户进入；SciArk 不预置任何学校地址。
      </p>
    </section>
  )
}

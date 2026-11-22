import { describe, expect, it } from 'vitest'
import { CAMPUS_DATABASES } from '../src/shared/sources'

describe('campus database catalogue', () => {
  it('lists all 30 school-subscribed platforms once', () => {
    expect(CAMPUS_DATABASES).toHaveLength(30)
    expect(new Set(CAMPUS_DATABASES.map((item) => item.name)).size).toBe(30)
  })

  it('uses neutral entry points every school can reach through its own WebVPN', () => {
    const byName = new Map(CAMPUS_DATABASES.map((item) => [item.name, item.url]))
    expect(byName.get('Web of Science')).toBe('http://webofscience.clarivate.cn/')
    expect(byName.get('SciFinder')).toBe('https://scifinder-n.cas.org/')
    expect(byName.get('国道博硕论文库 DDS')).toBe('http://www.oadds.cn/')
    expect(byName.get('外文电子图书')).toBe('https://www.iresearchbook.cn/')
    expect(byName.get('优秀传统文化视频库')).toBe('https://www.hnhzjcm.com/huazhijie_pc/#/')
    expect(byName.get('研知科研支持数据库')).toBe('https://yanzhi.kingbooks.com.cn/index.py')
    expect(byName.get('万方数据')).toBe('https://www.wanfangdata.com.cn/')
    expect(byName.get('超星图书')).toBe('http://www.sslibrary.com/')
    expect(byName.get('方正图书')).toBe('https://www.apabi.com/')
    expect(byName.get('化学工业出版社电子图书馆')).toBe('https://www.cipread.cn/#/index')
    expect(byName.get('懒人听书线上资源')).toBe('https://www.lrts.me/')
  })

  it('no longer hard-codes a single university mirror', () => {
    for (const item of CAMPUS_DATABASES) {
      expect(item.url, item.name).not.toMatch(/qust|211\.87\.158\.|da19d331/)
      expect(item.searchUrl ?? '', item.name).not.toMatch(/qust|211\.87\.158\.|da19d331/)
    }
  })

  it('every platform has an http(s) entry point', () => {
    for (const item of CAMPUS_DATABASES) {
      expect(item.url).toMatch(/^https?:\/\//)
    }
  })

  it('every platform has a built-in search address', () => {
    for (const item of CAMPUS_DATABASES) {
      expect(item.searchUrl, item.name).toMatch(/^https?:\/\//)
    }
    expect(CAMPUS_DATABASES.filter((item) => item.searchUrl?.includes('{q}'))).toHaveLength(17)
  })
})

/**
 * SciArk shared campus page bridge (M2.3/M2.4) — `sciark-campus-page@1`.
 *
 * This file is embedded verbatim by every native client so that WinUI 3,
 * Android and GTK 4 observe the same page structures:
 *   - WinUI   : `Views/CampusBrowserView.xaml.cs` reads it as an embedded resource
 *   - Android : `app/src/main/assets/campus-page.js`
 *   - GTK     : `include_str!("../../../shared/campus-page.js")`
 *
 * Contract (see protocol/native-core-v1.md, "Campus page bridge"):
 *   window.sciarkCampus.probe()
 *     -> { url, title, loginWall, captcha, forms[], candidates[], text }
 *   window.sciarkCampus.extract(limit?)
 *     -> { url, title, extraction: 'dom' | 'none', records[], warning? }
 *   window.sciarkCampus.fill(selector, value) -> boolean
 *   window.sciarkCampus.submit(selector)      -> boolean
 *   window.sciarkCampus.normalizeRecord(record) -> CampusRecord
 *
 * M2.3.1: 所有适配器与通用兜底的输出都经过 `normalizeRecord`，因此八个校园来源
 * 返回同一种题录形状 `{ title, authors[], year, venue, doi, abstract, url }`：
 * 空白压缩、年份为整数（未知为 0）、DOI 统一小写并去掉尾部标点、URL 为 http(s)
 * 绝对地址、作者去空去重。
 *
 * 逐来源夹具在 `platforms/shared/campus-fixtures/`，可重复检查命令：
 * 夹具检查器曾由 legacy desktop 隐藏窗口驱动，已随旧客户端退役。
 *
 * Rules: only read structure; never submit forms, never read cookies, never
 * touch password values. Inputs of type `password` are reported as type only.
 */
(function () {
  if (window.sciarkCampus && window.sciarkCampus.version === 'sciark-campus-page@1') return

  var VERSION = 'sciark-campus-page@1'
  var MAX_TEXT = 8000
  var MAX_FORMS = 10
  var MAX_FORM_INPUTS = 20
  var MAX_CANDIDATES = 8
  var MAX_SAMPLE_TITLES = 5
  var MAX_SELECTOR = 400
  var MAX_RECORDS = 50

  function clean(value, max) {
    return String(value == null ? '' : value)
      .replace(/\s+/g, ' ')
      .trim()
      .slice(0, max || 200)
  }

  function cssEscape(value) {
    try {
      if (window.CSS && CSS.escape) return CSS.escape(value)
    } catch (error) {
      /* fall through */
    }
    return String(value).replace(/[^a-zA-Z0-9_\u4e00-\u9fa5-]/g, function (ch) {
      return '\\' + ch
    })
  }

  function selectorOf(node) {
    if (!node || node.nodeType !== 1) return ''
    if (node.id) return '#' + cssEscape(node.id)
    var parts = []
    var current = node
    while (current && current.nodeType === 1 && parts.length < 4) {
      var part = current.tagName.toLowerCase()
      var classes = current.classList ? Array.prototype.slice.call(current.classList, 0, 2) : []
      if (classes.length) part += '.' + classes.map(cssEscape).join('.')
      var parent = current.parentElement
      if (parent) {
        var same = Array.prototype.filter.call(parent.children, function (child) {
          return child.tagName === current.tagName
        })
        if (same.length > 1) part += ':nth-of-type(' + (same.indexOf(current) + 1) + ')'
      }
      parts.unshift(part)
      if (current.id) {
        parts[0] = '#' + cssEscape(current.id)
        break
      }
      current = parent
    }
    return parts.join(' > ').slice(0, MAX_SELECTOR)
  }

  function textOf(node) {
    if (!node) return ''
    return clean(node.textContent, 400)
  }

  function absoluteUrl(href) {
    var raw = clean(href, 1000)
    if (!raw) return ''
    try {
      return new URL(raw, location.href).href
    } catch (error) {
      return raw
    }
  }

  function looksLikeLoginText(text) {
    return /统一身份认证|账号登录|用户名.{0,12}密码|密码.{0,12}(登录|登陆)|please\s+sign\s*in\s+to\s+continue/i.test(text)
  }

  function detectLoginWall(contentCount) {
    // 门户站点常把个人登录框折在页面某处（例如 IEEE 的 personal sign-in），
    // 只要当前页已能识别出成行的文献条目，就说明用户已经进到了可检索的页面。
    if (contentCount >= 1) return false
    try {
      var password = document.querySelector('input[type="password"]')
      if (password) {
        var box = password.getBoundingClientRect()
        if (box.width > 4 && box.height > 4) return true
      }
    } catch (error) {
      /* ignore */
    }
    // Only real login containers count. Treating every <form> as a login wall misfires on
    // scholarly search pages, whose header merely carries a "Sign In" link.
    var probeNodes = document.querySelectorAll(
      '.login, .login-box, #login, #loginForm, form[action*="login" i], form[action*="cas" i], form[action*="auth" i]'
    )
    for (var i = 0; i < probeNodes.length && i < 8; i += 1) {
      if (looksLikeLoginText(textOf(probeNodes[i]))) return true
    }
    return /请先登录|登录后查看|会话已过期|session\s+(has\s+)?expired/i.test(
      clean(document.body && document.body.innerText, 1200)
    )
  }

  function detectCaptcha() {
    try {
      if (document.querySelector('input[name*="captcha" i], input[id*="captcha" i], img[src*="captcha" i]')) return true
      if (document.querySelector('[class*="captcha" i], [class*="验证码"]')) return true
    } catch (error) {
      /* ignore */
    }
    return false
  }

  function probeForms() {
    var forms = []
    var nodes = document.querySelectorAll('form')
    for (var i = 0; i < nodes.length && forms.length < MAX_FORMS; i += 1) {
      var form = nodes[i]
      var inputs = []
      var fields = form.querySelectorAll('input, select, textarea')
      for (var j = 0; j < fields.length && inputs.length < MAX_FORM_INPUTS; j += 1) {
        var field = fields[j]
        var type = String(field.getAttribute('type') || field.tagName).toLowerCase()
        if (type === 'hidden') continue
        var name = clean(field.getAttribute('name'), 120)
        var placeholder = clean(field.getAttribute('placeholder') || field.getAttribute('aria-label'), 160)
        if (!name && !placeholder && type !== 'submit' && type !== 'button') continue
        inputs.push({ name: name, type: type, placeholder: placeholder, selector: selectorOf(field) })
      }
      forms.push({
        selector: selectorOf(form),
        action: clean(form.getAttribute('action'), 500),
        method: clean(form.getAttribute('method'), 10).toLowerCase() || 'get',
        inputs: inputs
      })
    }
    return forms
  }

  function uniqueContainers(selectors, limit) {
    var seen = []
    var containers = []
    for (var i = 0; i < selectors.length; i += 1) {
      var nodes = []
      try {
        nodes = Array.prototype.slice.call(document.querySelectorAll(selectors[i]), 0, 6)
      } catch (error) {
        nodes = []
      }
      for (var j = 0; j < nodes.length; j += 1) {
        if (seen.indexOf(nodes[j]) >= 0) continue
        seen.push(nodes[j])
        containers.push(nodes[j])
        if (containers.length >= limit) return containers
      }
    }
    return containers
  }

  function probeCandidates() {
    var containers = uniqueContainers(
      [
        'table tbody',
        'app-record',
        'xpl-results-item',
        'li.ResultItem',
        'div.result-item',
        '[class*="result-list"] > div',
        '[class*="resultList"] > div',
        '[class*="search-list"] > div',
        '[class*="searchList"] > div',
        '[class*="result"] > li',
        '[class*="result"] > div',
        '[class*="list"] > li',
        '[class*="item"] > li'
      ],
      40
    )
    if (containers.length === 0) containers = uniqueContainers(['table tbody', 'ul', 'ol'], 20)
    var candidates = []
    for (var i = 0; i < containers.length && candidates.length < MAX_CANDIDATES; i += 1) {
      var node = containers[i]
      var children = node.children ? Array.prototype.slice.call(node.children, 0, 6) : []
      var titles = []
      for (var j = 0; j < children.length && titles.length < MAX_SAMPLE_TITLES; j += 1) {
        var text = textOf(children[j])
        if (text.length > 8) titles.push(text.slice(0, 140))
      }
      if (titles.length === 0) continue
      candidates.push({ selector: selectorOf(node), count: node.children ? node.children.length : 0, sampleTitles: titles })
    }
    return candidates
  }

  // ---- extraction adapters -------------------------------------------------

  function first(node, selectors) {
    for (var i = 0; i < selectors.length; i += 1) {
      var found = null
      try {
        found = node.querySelector(selectors[i])
      } catch (error) {
        found = null
      }
      if (found) return found
    }
    return null
  }

  function textList(node, selectors) {
    var target = first(node, selectors)
    if (!target) return []
    var raw = clean(target.textContent, 600)
    if (!raw) return []
    return raw
      .split(/[;；]|\u00b7|\s{2,}/)
      .map(function (item) {
        return clean(item.replace(/^[\d\s,，]+/, ''), 80)
      })
      .filter(function (item) {
        return item.length > 0
      })
  }

  function yearFrom(text) {
    var match = /(19|20)\d{2}/.exec(String(text || ''))
    return match ? parseInt(match[0], 10) : 0
  }

  // ---- 题录归一化（M2.3.1）-------------------------------------------------
  // 各来源的 DOM 千差万别：标题里可能有连续空白、作者列表可能重复或带空项、
  // 年份可能是 "2024年" 或缺失、DOI 可能是大写且带句号、链接可能是相对地址。
  // 所有适配器与 genericExtract 都走 normalizeRecord，保证原生客户端拿到同一种
  // 题录形状，不需要各自再清洗。

  function normalizeAuthors(value) {
    var list = []
    if (Array.isArray(value)) list = value
    else if (typeof value === 'string') list = value.split(/[;；]/)
    var out = []
    var seen = {}
    for (var i = 0; i < list.length; i += 1) {
      var name = clean(list[i], 120)
      if (!name) continue
      var key = name.toLowerCase()
      if (seen[key]) continue
      seen[key] = true
      out.push(name)
    }
    return out.slice(0, 50)
  }

  function normalizeYear(value) {
    if (typeof value === 'number') {
      if (!isFinite(value)) return 0
      var numeric = Math.floor(value)
      return numeric >= 1000 && numeric <= 2999 ? numeric : 0
    }
    var raw = clean(value, 60)
    if (!raw) return 0
    var parsed = parseInt(raw, 10)
    if (!isNaN(parsed) && parsed >= 1000 && parsed <= 2999) return parsed
    // "2024年" / "第3期 2024" / "Published 2024" 之类的文本再兜底找一次四位年份。
    return yearFrom(raw) || 0
  }

  function normalizeDoi(value) {
    var text = String(value == null ? '' : value)
    var doi = text
      .replace(/\s+/g, '')
      .replace(/^doi\s*[:：]\s*/i, '')
      .replace(/^https?:\/\/(?:dx\.)?doi\.org\//i, '')
      .replace(/[.,;:，。；：、)\]}>'"”’]+$/, '')
      .toLowerCase()
    if (!/^10\.\d{4,9}\//.test(doi)) {
      // 适配器偶尔会把整段摘要/引用当 DOI 候选，这里再按标准前缀捞一次。
      var found = /10\.\d{4,9}\/[-._;()/:a-z0-9]+/i.exec(text)
      doi = found ? found[0].replace(/[.,;:，。；：、]+$/, '').toLowerCase() : ''
    }
    return /^10\.\d{4,9}\/\S+$/.test(doi) ? doi.slice(0, 200) : ''
  }

  function normalizeUrl(value) {
    var raw = String(value == null ? '' : value)
    if (!raw.trim()) return ''
    var absolute = absoluteUrl(raw)
    // 题录链接只保留可直接打开的 http(s) 地址；javascript:/about:blank 一律丢弃。
    return /^https?:\/\//i.test(absolute) ? absolute.slice(0, 1000) : ''
  }

  /**
   * 统一题录字段。未知字段给安全空值，绝不抛错。
   * @param {object} record 适配器或通用兜底产出的原始记录
   * @returns {{title:string,authors:string[],year:number,venue:string,doi:string,abstract:string,url:string}}
   */
  function normalizeRecord(record) {
    var source = record && typeof record === 'object' ? record : {}
    return {
      title: clean(source.title, 400),
      authors: normalizeAuthors(source.authors),
      year: normalizeYear(source.year),
      venue: clean(source.venue, 200),
      doi: normalizeDoi(source.doi),
      abstract: clean(source.abstract, 1200),
      url: normalizeUrl(source.url)
    }
  }

  var ADAPTERS = [
    {
      id: 'cnki',
      // 结构优先：经 WebVPN 代理后 location.hostname 一律是 wvpn.*，
      // 只按主机名选适配器会全部落到通用兜底，所以先看页面结构。
      probe: '.result-table-list',
      test: function (host) {
        return host.indexOf('cnki.net') >= 0
      },
      rows: 'table.result-table-list tbody tr, .result-table-list tbody tr',
      map: function (row) {
        var link = first(row, ['td.name a', '.name a', 'a.fz14'])
        var doiNode = first(row, ['.doi', 'td:nth-child(6)'])
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['td.author', '.author']),
          venue: textOf(first(row, ['td.source', '.source'])),
          year: yearFrom(textOf(first(row, ['td.date', '.date']))),
          doi: clean(doiNode && doiNode.textContent, 80).replace(/^DOI[:：]\s*/i, '')
        }
      }
    },
    {
      id: 'webofscience',
      probe: 'app-record, #searchResults .search-results-item',
      test: function (host) {
        return host.indexOf('webofscience') >= 0
      },
      rows: 'app-record, #searchResults .search-results-item, .search-results-item',
      map: function (row) {
        var link = first(row, ['a.title', '.title a', '.title'])
        var meta = row.querySelectorAll('.meta-data, .summary')
        var doi = ''
        for (var i = 0; i < meta.length; i += 1) {
          var match = /10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(meta[i]))
          if (match) {
            doi = match[0]
            break
          }
        }
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.authors', '.author']),
          venue: textOf(first(row, ['.source-title', '.source'])),
          year: yearFrom(textOf(first(row, ['.published-year', '.date', '.year']))),
          doi: doi
        }
      }
    },
    {
      id: 'sciencedirect',
      probe: 'li.ResultItem, .search-result-item',
      test: function (host) {
        return host.indexOf('sciencedirect') >= 0 || host.indexOf('elsevier') >= 0
      },
      rows: 'li.ResultItem, div.result-item, .search-result-item',
      map: function (row) {
        var link = first(row, ['a.result-item-title', 'h2 a', 'h3 a', '.title a'])
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.authors', '.author-group', '.author']),
          venue: textOf(first(row, ['.publication-title', '.js-publication'])),
          year: yearFrom(textOf(first(row, ['.publication-year', '.js-year']))) || yearFrom(textOf(row)),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'ieee',
      probe: 'xpl-results-item',
      test: function (host) {
        return host.indexOf('ieee') >= 0
      },
      rows: 'xpl-results-item, li.List-item, .List-item',
      map: function (row) {
        var link = first(row, ['h3 a', 'a.result-title-link', '.title a'])
        var description = textOf(first(row, ['p.description', '.description', '.publisher-info']))
        // IEEE 的 description 形如
        // "Journal: IEEE Journal of X|Year: 2024|Volume: 2|Pages: 1-9"，
        // 直接整串当出处会把 "Year: … | Volume: …" 一起带进题录。
        var parts = description.split('|').map(function (part) {
          return clean(part, 140)
        })
        var venue = ''
        for (var i = 0; i < parts.length; i += 1) {
          var typed = /^(?:Journal|Book|Conference|Standard|Trade Journal):\s*(.+)$/i.exec(parts[i])
          if (typed) {
            venue = typed[1]
            break
          }
        }
        if (!venue) {
          for (var j = 0; j < parts.length; j += 1) {
            if (/^(?:Year|Volume|Pages|ISSN|DOI|Publisher):/i.test(parts[j])) continue
            if (parts[j]) {
              venue = parts[j]
              break
            }
          }
        }
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.author', '.authors', '.author-list']),
          venue: clean(venue, 160),
          year: yearFrom(description) || yearFrom(textOf(row)),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'wiley',
      probe: '.issue-item, [class*="issue-item__title"]',
      test: function (host) {
        return host.indexOf('wiley') >= 0 || host.indexOf('onlinelibrary') >= 0
      },
      rows: '.issue-item, li.issue-item',
      map: function (row) {
        var link = first(row, [
          'a.issue-item__title',
          'h2.issue-item__title a',
          'h3.issue-item__title a',
          '.issue-item__title a',
          'h3 a',
          '.title a'
        ])
        // Wiley 的 meta 形如
        // "Journal of Food Science, Volume 12, Issue 3, Pages 100-110, 2024"，
        // 整串当出处会把卷期页码带进题录，所以按逗号切分后跳过卷/期/页/年份段。
        var meta = textOf(first(row, ['.issue-item__meta', '.meta__details', '.comma__meta']))
        var venueParts = []
        var parts = meta ? meta.split(/[,;]/) : []
        for (var i = 0; i < parts.length; i += 1) {
          var part = clean(parts[i], 160)
          if (!part) continue
          if (/^(?:vol|volume|iss|issue|no|number|page|pages|pp|doi|http|www)\b/i.test(part)) continue
          if (/^[\d\s.:-]+$/.test(part)) continue
          venueParts.push(part)
        }
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.issue-item__authors', '.comma__author', '.authors', '.author']),
          venue: clean(venueParts.join(', '), 160),
          year: yearFrom(meta) || yearFrom(textOf(row)),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'wanfang',
      probe: '.ResultList .Item, .normal-list .item, .normal-list .list-item',
      test: function (host) {
        return host.indexOf('wanfangdata') >= 0
      },
      rows: '.ResultList .Item, .result-list .item, .normal-list .item, .normal-list .list-item',
      map: function (row) {
        var link = first(row, ['.title a', 'a.title', 'h3 a'])
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.author', '.authors']),
          venue: textOf(first(row, ['.source', '.periodical'])),
          year: yearFrom(textOf(first(row, ['.date', '.year']))),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'acs',
      probe: '.search-result__item, .articleList .articleList-item, .search-result__article',
      test: function (host) {
        return host.indexOf('pubs.acs.org') >= 0 || host.indexOf('acs.org') >= 0
      },
      rows: '.search-result__item, .articleList .articleList-item, .search-result__article',
      map: function (row) {
        var link = first(row, ['a.article-title', '.search-result__title a', 'h2 a', 'h3 a', 'a[href*="/doi/"]'])
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.article__author', '.authors', '.author', '[class*="author" i]']),
          venue: textOf(first(row, ['.article__journal', '.journal', '.source', '[class*="journal" i]'])),
          year: yearFrom(textOf(row)),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'rsc',
      probe: '.search-results-list li, .search-result-item, .result-item',
      test: function (host) {
        return host.indexOf('pubs.rsc.org') >= 0 || host.indexOf('rsc.org') >= 0
      },
      rows: '.search-results-list li, .search-result-item, .result-item',
      map: function (row) {
        var link = first(row, ['a[href*="/article/"]', '.title a', 'h3 a', 'a.title'])
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.authors', '.author', '[class*="author" i]']),
          venue: textOf(first(row, ['.journal', '.source', '[class*="journal" i]'])),
          year: yearFrom(textOf(row)),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'cqvip',
      probe: '.search-result-list .result-item, .cqvip-result-list .result-item',
      test: function (host) {
        return host.indexOf('cqvip') >= 0
      },
      rows: '.search-result-list .result-item, .cqvip-result-list .result-item',
      map: function (row) {
        var link = first(row, ['.title a', 'h3 a', 'a.title'])
        return {
          title: textOf(link),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: textList(row, ['.author', '.authors']),
          venue: textOf(first(row, ['.source', '.periodical', '.journal'])),
          year: yearFrom(textOf(first(row, ['.date', '.year', '.time']))),
          doi: clean((/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(textOf(row)) || [''])[0], 100)
        }
      }
    },
    {
      id: 'scholar',
      probe: '.gs_r, .gs_ri',
      test: function (host) {
        return host.indexOf('scholar.google') >= 0
      },
      rows: '.gs_r, .gs_ri',
      map: function (row) {
        var link = first(row, ['.gs_rt a', 'h3 a', 'a'])
        var meta = textOf(first(row, ['.gs_a']))
        var authors = meta
          ? meta
              .split('-')[0]
              .split(',')
              .map(function (item) {
                return clean(item, 80)
              })
              .filter(Boolean)
          : []
        return {
          title: textOf(first(row, ['.gs_rt a', 'h3 a'])),
          url: absoluteUrl(link && link.getAttribute('href')),
          authors: authors,
          // gs_a 形如 "张三, 李四 - 计算机学报, 2024 - 北京: 科学出版社"：去掉年份后
          // 还要清掉残留的首尾逗号，否则出处末尾会挂一个 "计算机学报,"。
          venue: clean(
            (meta.split('-')[1] || '')
              .replace(/\d{4}/g, '')
              .replace(/^[\s,，;；]+|[\s,，;；]+$/g, ''),
            160
          ),
          year: yearFrom(meta),
          doi: ''
        }
      }
    }
  ]

  function genericExtract(limit) {
    var containers = uniqueContainers(
      [
        'table tbody',
        '[class*="result"] > li',
        '[class*="result"] > div',
        '[class*="list"] > li',
        '[class*="item"] > li',
        'main li',
        'article'
      ],
      80
    )
    var records = []
    for (var i = 0; i < containers.length && records.length < limit; i += 1) {
      var rows = containers[i].children ? Array.prototype.slice.call(containers[i].children) : []
      if (rows.length < 2) rows = [containers[i]]
      for (var j = 0; j < rows.length && records.length < limit; j += 1) {
        var row = rows[j]
        var link = first(row, ['a[href]'])
        if (!link) continue
        if (row.closest && row.closest('nav, header, footer, aside')) continue
        var text = textOf(row)
        // 通用兜底同样走 normalizeRecord，保证与适配器输出字段一致。
        var record = normalizeRecord({
          title: textOf(link),
          url: absoluteUrl(link.getAttribute('href')),
          authors: textList(row, ['.author', '.authors', '[class*="author" i]']),
          venue: textOf(first(row, ['.source', '.journal', '[class*="source" i]'])),
          year: yearFrom(text),
          doi: (/10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/.exec(text) || [''])[0],
          abstract: ''
        })
        if (record.title.length < 12) continue
        if (/^(search|home|login|sign in|search history|browse|help|about|contact|menu|all)$/i.test(record.title)) continue
        records.push(record)
      }
    }
    return records
  }

  function dedupe(records) {
    var seen = {}
    var out = []
    for (var i = 0; i < records.length; i += 1) {
      var record = records[i]
      if (!record || !record.title) continue
      var key = String(record.doi || record.title).toLowerCase()
      if (seen[key]) continue
      seen[key] = true
      out.push(record)
    }
    return out
  }

  function probe() {
    var records = collectRecords(3)
    return {
      url: location.href,
      title: clean(document.title, 300),
      loginWall: detectLoginWall(records.length),
      captcha: detectCaptcha(),
      forms: probeForms(),
      candidates: probeCandidates(),
      text: clean(document.body && document.body.innerText, MAX_TEXT)
    }
  }

  function pickAdapter(host) {
    // 先按页面结构判定：经 WebVPN 代理后 location.hostname 一律是 `wvpn.*`，
    // 只按主机名判定会让所有站点落到通用兜底，抓到导航链接而不是文献。
    for (var i = 0; i < ADAPTERS.length; i += 1) {
      var probe = ADAPTERS[i].probe
      if (!probe) continue
      try {
        if (document.querySelector(probe)) return ADAPTERS[i]
      } catch (error) {
        /* 选择器写错时继续尝试下一个 */
      }
    }
    for (var j = 0; j < ADAPTERS.length; j += 1) {
      try {
        if (ADAPTERS[j].test(host)) return ADAPTERS[j]
      } catch (error) {
        /* ignore */
      }
    }
    return null
  }

  function collectRecords(max) {
    var host = String(location.hostname || '').toLowerCase()
    var adapter = pickAdapter(host)
    var records = []
    if (adapter) {
      var nodes = []
      try {
        nodes = Array.prototype.slice.call(document.querySelectorAll(adapter.rows), 0, max * 2)
      } catch (error) {
        nodes = []
      }
      for (var j = 0; j < nodes.length && records.length < max; j += 1) {
        try {
          // 统一入口：适配器 map() 之后立刻归一化，客户端无需再各自清洗字段。
          var mapped = normalizeRecord(adapter.map(nodes[j]))
          if (mapped.title && mapped.title.length > 3) records.push(mapped)
        } catch (error) {
          /* skip malformed row */
        }
      }
    }
    if (records.length === 0) records = genericExtract(max)
    return dedupe(records).slice(0, max)
  }

  function extract(limit) {
    var max = Math.min(MAX_RECORDS, Math.max(1, parseInt(limit, 10) || 25))
    var records = collectRecords(max)
    var warning = ''
    if (records.length === 0) {
      warning = detectLoginWall()
        ? '当前页面看起来是登录页：请先在该窗口完成学校登录，再回到结果页提取。'
        : '未在当前页识别到文献条目：请确认已打开检索结果页，或改用 RIS 导入。'
    }
    return {
      url: location.href,
      title: clean(document.title, 300),
      extraction: records.length ? 'dom' : 'none',
      records: records,
      warning: warning
    }
  }

  function fill(selector, value) {
    try {
      var node = document.querySelector(selector)
      if (!node) return false
      node.focus()
      node.value = String(value == null ? '' : value)
      node.dispatchEvent(new Event('input', { bubbles: true }))
      node.dispatchEvent(new Event('change', { bubbles: true }))
      return true
    } catch (error) {
      return false
    }
  }

  function submit(selector) {
    try {
      var form = document.querySelector(selector)
      if (!form) return false
      if (typeof form.requestSubmit === 'function') form.requestSubmit()
      else form.submit()
      return true
    } catch (error) {
      return false
    }
  }

  function isVisible(node) {
    if (!node) return false
    try {
      var rect = node.getBoundingClientRect()
      if (rect.width < 8 || rect.height < 8) return false
      var style = window.getComputedStyle ? window.getComputedStyle(node) : null
      if (style && (style.display === 'none' || style.visibility === 'hidden')) return false
      return true
    } catch (error) {
      return true
    }
  }

  function safeClosest(node, selector) {
    try {
      return node && node.closest ? node.closest(selector) : null
    } catch (error) {
      return null
    }
  }

  function findSearchInput() {
    var nodes = document.querySelectorAll('input')
    var best = null
    var bestScore = 0
    var skipTypes = {
      password: true,
      hidden: true,
      checkbox: true,
      radio: true,
      submit: true,
      button: true,
      file: true,
      image: true,
      range: true,
      color: true,
      date: true,
      number: true
    }
    for (var i = 0; i < nodes.length; i += 1) {
      var node = nodes[i]
      var type = String(node.getAttribute('type') || 'text').toLowerCase()
      if (skipTypes[type]) continue
      if (!isVisible(node)) continue
      var form = safeClosest(node, 'form')
      if (form) {
        if (form.querySelector('input[type="password"]')) continue
        var action = String(form.getAttribute('action') || '').toLowerCase()
        if (/login|signin|sign-in|signup|register|passport|sso|authserver/.test(action)) continue
      }
      var descriptor = [
        node.getAttribute('name') || '',
        node.id || '',
        node.getAttribute('placeholder') || '',
        node.getAttribute('aria-label') || '',
        node.getAttribute('title') || '',
        node.className || ''
      ].join(' ')
      var score = 0
      if (type === 'search') score += 50
      if (/search|query|keyword|(^|\s)q(\s|$)|(^|\s)kw(\s|$)|(^|\s)wd(\s|$)|serch|检索|搜索|关键词|题名|主题/i.test(descriptor)) {
        score += 30
      }
      if (form && String(form.getAttribute('role') || '').toLowerCase() === 'search') score += 20
      if (form && /search/i.test(String(form.className || form.id || ''))) score += 15
      if (safeClosest(node, '[role="search"], .search, [class*="search" i]')) score += 10
      if (score > bestScore) {
        bestScore = score
        best = node
      }
    }
    return best
  }

  function buttonText(node) {
    if (!node) return ''
    return clean(node.innerText || node.textContent || node.value || node.getAttribute('aria-label') || '', 80)
  }

  function findSearchButton(input) {
    var form = safeClosest(input, 'form')
    var scopes = []
    if (form) scopes.push(form)
    if (input.parentElement) scopes.push(input.parentElement)
    if (input.parentElement && input.parentElement.parentElement) scopes.push(input.parentElement.parentElement)
    for (var s = 0; s < scopes.length; s += 1) {
      var candidates = []
      try {
        candidates = scopes[s].querySelectorAll(
          'button, input[type="submit"], input[type="button"], [role="button"]'
        )
      } catch (error) {
        candidates = []
      }
      var fallback = null
      for (var i = 0; i < candidates.length && i < 28; i += 1) {
        var candidate = candidates[i]
        if (!isVisible(candidate)) continue
        var type = String(candidate.getAttribute('type') || '').toLowerCase()
        var text = buttonText(candidate)
        if (/检索|搜索|查询|search|find|go|提交/i.test(text)) return candidate
        if (!fallback && (type === 'submit' || candidate.tagName === 'BUTTON')) fallback = candidate
      }
      if (fallback) return fallback
    }
    return null
  }

  /**
   * Fill the page's visible search box and trigger its own search control. This is an ordinary
   * user-session search: login walls, CAPTCHA pages and password forms are never touched.
   */
  function autoSearch(query) {
    var q = clean(query, 300)
    if (!q) return { submitted: false, reason: 'empty-query' }
    var records = collectRecords(2)
    if (detectLoginWall(records.length)) return { submitted: false, reason: 'login-wall' }
    if (detectCaptcha()) return { submitted: false, reason: 'captcha' }
    var input = findSearchInput()
    if (!input) return { submitted: false, reason: 'no-search-input' }
    try {
      input.focus()
      var setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')
      if (setter && typeof setter.set === 'function') setter.set.call(input, q)
      else input.value = q
      input.dispatchEvent(new Event('input', { bubbles: true }))
      input.dispatchEvent(new Event('change', { bubbles: true }))
    } catch (error) {
      return { submitted: false, reason: 'fill-failed' }
    }
    var button = findSearchButton(input)
    if (button) {
      try {
        button.click()
        return { submitted: true, reason: 'clicked', selector: selectorOf(input) }
      } catch (error) {
        /* fall through to form submit */
      }
    }
    var form = safeClosest(input, 'form')
    if (form) {
      try {
        if (typeof form.requestSubmit === 'function') form.requestSubmit()
        else form.submit()
        return { submitted: true, reason: 'form-submit', selector: selectorOf(input) }
      } catch (error) {
        /* fall through to keyboard */
      }
    }
    try {
      input.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true })
      )
      input.dispatchEvent(
        new KeyboardEvent('keyup', { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true })
      )
      return { submitted: true, reason: 'enter-key', selector: selectorOf(input) }
    } catch (error) {
      return { submitted: false, reason: 'submit-failed' }
    }
  }

  function pageText(max) {
    var cap = Math.min(60000, Math.max(1000, parseInt(max, 10) || 30000))
    return clean(document.body && document.body.innerText, cap)
  }

  window.sciarkCampus = {
    version: VERSION,
    probe: probe,
    extract: extract,
    fill: fill,
    submit: submit,
    autoSearch: autoSearch,
    pageText: pageText,
    normalizeRecord: normalizeRecord
  }
})()

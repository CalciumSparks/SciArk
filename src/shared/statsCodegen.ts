import type { DatasetColumn, DataRow, StatsSpec } from './types'

export interface ResolvedStatsSpec {
  kind: StatsSpec['kind']
  groupColumn?: string
  valueColumn?: string
  numericColumns?: string[]
  correlationColumns?: string[]
  method?: 'pearson' | 'spearman'
  yColumn?: string
  xColumns?: string[]
}

function columnName(columns: DatasetColumn[], key?: string): string | undefined {
  if (!key) return undefined
  return columns.find((column) => column.key === key)?.name ?? key
}

export function resolveStatsSpec(columns: DatasetColumn[], spec: StatsSpec): ResolvedStatsSpec {
  return {
    kind: spec.kind,
    groupColumn: columnName(columns, spec.groupField),
    valueColumn: columnName(columns, spec.valueField),
    numericColumns: spec.fields?.map((key) => columnName(columns, key) ?? key),
    correlationColumns: spec.fields?.map((key) => columnName(columns, key) ?? key),
    method: spec.method,
    yColumn: columnName(columns, spec.y),
    xColumns: spec.xs?.map((key) => columnName(columns, key) ?? key)
  }
}

function json(value: unknown): string {
  return JSON.stringify(value)
}

const PYTHON_HEADER = `import json, sys
import pandas as pd
import numpy as np
from scipy import stats

def load(path):
    return pd.read_csv(path, encoding="utf-8-sig")

def numeric(df, name):
    return pd.to_numeric(df[name], errors="coerce")

def clean_pair(df, names):
    out = df[list(names)].copy()
    for name in names:
        out[name] = pd.to_numeric(out[name], errors="coerce")
    return out.dropna()

def finish(test, statistic, p, df=None, effect=None, n=None, extra=None):
    print(json.dumps({
        "test": test,
        "statistic": None if statistic is None else float(statistic),
        "p": None if p is None else float(p),
        "df": None if df is None else float(df),
        "effect": None if effect is None else float(effect),
        "n": None if n is None else int(n),
        "extra": extra or {}
    }, ensure_ascii=False))
`

function pythonBody(spec: ResolvedStatsSpec): string {
  if (spec.kind === 'descriptive') {
    return `names = ${json(spec.numericColumns ?? [])}
summary = {}
for name in names:
    values = numeric(df, name).dropna()
    summary[name] = {"n": int(values.size), "mean": float(values.mean()) if values.size else None, "sd": float(values.std(ddof=1)) if values.size > 1 else None}
print(json.dumps({"test": "descriptive", "statistic": None, "p": None, "df": None, "effect": None, "n": int(len(df)), "extra": summary}, ensure_ascii=False))`
  }
  if (spec.kind === 'group-compare') {
    return `group = ${json(spec.groupColumn)}
value = ${json(spec.valueColumn)}
frame = df[[group, value]].copy()
frame[value] = pd.to_numeric(frame[value], errors="coerce")
frame = frame.dropna()
groups = [frame[frame[group].astype(str) == str(level)][value] for level in pd.unique(frame[group])]
groups = [g for g in groups if len(g) >= 2]
if len(groups) == 2:
    a, b = groups
    res = stats.ttest_ind(a, b, equal_var=False)
    n1, n2 = len(a), len(b)
    v1, v2 = a.var(ddof=1), b.var(ddof=1)
    df_welch = (v1/n1 + v2/n2) ** 2 / ((v1/n1) ** 2/(n1-1) + (v2/n2) ** 2/(n2-1))
    pooled = np.sqrt(((n1-1)*v1 + (n2-1)*v2) / (n1+n2-2))
    d = (a.mean() - b.mean()) / pooled if pooled else None
    finish("welch", res.statistic, res.pvalue, df_welch, d, n1+n2, {"groups": [str(x) for x in pd.unique(frame[group])]})
elif len(groups) > 2:
    res = stats.f_oneway(*groups)
    grand = frame[value].mean()
    ssb = sum(len(g) * (g.mean() - grand) ** 2 for g in groups)
    ssw = sum(((g - g.mean()) ** 2).sum() for g in groups)
    eta2 = ssb / (ssb + ssw)
    finish("anova", res.statistic, res.pvalue, None, eta2, len(frame), {"k": len(groups)})
else:
    finish("none", None, None)`
  }
  if (spec.kind === 'correlation') {
    const fields = spec.correlationColumns ?? []
    return `names = ${json(fields)}
method = ${json(spec.method ?? 'pearson')}
results = []
for i in range(len(names)):
    for j in range(i + 1, len(names)):
        pair = clean_pair(df, [names[i], names[j]])
        if len(pair) < 3:
            continue
        if method == "spearman":
            res = stats.spearmanr(pair[names[i]], pair[names[j]])
        else:
            res = stats.pearsonr(pair[names[i]], pair[names[j]])
        results.append({"x": names[i], "y": names[j], "r": float(res.statistic), "p": float(res.pvalue), "n": int(len(pair))})
first = results[0] if results else None
finish("correlation", first and first["r"], first and first["p"], None, first and first["r"], first and first["n"], {"pairs": results})`
  }
  if (spec.kind === 'regression') {
    return `y = ${json(spec.yColumn)}
xs = ${json(spec.xColumns ?? [])}
import statsmodels.api as sm
frame = clean_pair(df, [y] + xs)
design = sm.add_constant(frame[xs].astype(float))
model = sm.OLS(frame[y].astype(float), design).fit()
coefs = {k: float(v) for k, v in model.params.items()}
finish("ols", float(model.rsquared), float(model.f_pvalue), None, float(model.rsquared), int(model.nobs), {"coef": coefs, "r2": float(model.rsquared)})`
  }
  return `finish("unsupported", None, None)`
}

export function generatePythonScript(spec: ResolvedStatsSpec): string {
  return `${PYTHON_HEADER}
df = load(sys.argv[1])
${pythonBody(spec)}
`
}

const R_HEADER = `args <- commandArgs(trailingOnly = TRUE)
df <- read.csv(args[1], fileEncoding = "UTF-8-BOM", check.names = FALSE)
num <- function(x) {
  out <- suppressWarnings(as.numeric(x))
  if (is.na(out)) 'NA' else formatC(out, digits = 12, format = 'g')
}
emit <- function(test, statistic, p, dfree = NA, effect = NA, n = NA) {
  cat('SARK_TEST=', test, '\\n', sep = '')
  cat('SARK_STAT=', num(statistic), '\\n', sep = '')
  cat('SARK_P=', num(p), '\\n', sep = '')
  cat('SARK_DF=', num(dfree), '\\n', sep = '')
  cat('SARK_EFFECT=', num(effect), '\\n', sep = '')
  cat('SARK_N=', num(n), '\\n', sep = '')
}
`

function rLiteral(value: string | undefined): string {
  return value === undefined ? 'NA' : JSON.stringify(value)
}

function rBody(spec: ResolvedStatsSpec): string {
  if (spec.kind === 'descriptive') {
    return `names <- c(${(spec.numericColumns ?? []).map(rLiteral).join(', ')})
for (name in names) {
  values <- suppressWarnings(as.numeric(df[[name]]))
  values <- values[!is.na(values)]
  cat('SARK_DESC=', name, ',', length(values), ',', if (length(values)) num(mean(values)) else 'NA', ',', if (length(values) > 1) num(sd(values)) else 'NA', '\\n', sep = '')
}
emit('descriptive', NA, NA, NA, NA, nrow(df))`
  }
  if (spec.kind === 'group-compare') {
    return `group <- ${rLiteral(spec.groupColumn)}
value <- ${rLiteral(spec.valueColumn)}
frame <- df[c(group, value)]
frame[[value]] <- suppressWarnings(as.numeric(frame[[value]]))
frame <- frame[!is.na(frame[[value]]), ]
levels <- unique(as.character(frame[[group]]))
if (length(levels) == 2) {
  a <- frame[[value]][frame[[group]] == levels[1]]
  b <- frame[[value]][frame[[group]] == levels[2]]
  test <- t.test(a, b, var.equal = FALSE)
  n1 <- length(a); n2 <- length(b)
  v1 <- var(a); v2 <- var(b)
  pooled <- sqrt(((n1 - 1) * v1 + (n2 - 1) * v2) / (n1 + n2 - 2))
  d <- (mean(a) - mean(b)) / pooled
  emit('welch', unname(test$statistic), test$p.value, unname(test$parameter), d, n1 + n2)
} else if (length(levels) > 2) {
  frame$g <- factor(frame[[group]])
  model <- aov(frame[[value]] ~ frame$g)
  tab <- summary(model)[[1]]
  f <- tab[['F value']][1]; p <- tab[['Pr(>F)']][1]
  ssb <- tab[['Sum Sq']][1]; ssw <- tab[['Sum Sq']][2]
  emit('anova', f, p, tab[['Df']][1], ssb / (ssb + ssw), nrow(frame))
} else { emit('none', NA, NA) }`
  }
  if (spec.kind === 'correlation') {
    return `names <- c(${(spec.correlationColumns ?? []).map(rLiteral).join(', ')})
method <- ${rLiteral(spec.method ?? 'pearson')}
results <- list()
for (i in seq_len(length(names) - 1)) {
  for (j in (i + 1):length(names)) {
    x <- suppressWarnings(as.numeric(df[[names[i]]]))
    y <- suppressWarnings(as.numeric(df[[names[j]]]))
    keep <- !is.na(x) & !is.na(y)
    if (sum(keep) < 3) next
    test <- cor.test(x[keep], y[keep], method = method)
    results[[length(results) + 1]] <- list(x = names[i], y = names[j], r = unname(test$estimate), p = test$p.value, n = sum(keep))
  }
}
first <- if (length(results)) results[[1]] else list(r = NA, p = NA, n = NA)
emit('correlation', first$r, first$p, NA, first$r, first$n)`
  }
  if (spec.kind === 'regression') {
    return `y <- ${rLiteral(spec.yColumn)}
xs <- c(${(spec.xColumns ?? []).map(rLiteral).join(', ')})
frame <- df[c(y, xs)]
for (name in c(y, xs)) frame[[name]] <- suppressWarnings(as.numeric(frame[[name]]))
frame <- frame[complete.cases(frame), ]
formula <- as.formula(paste0('\`', y, '\`', ' ~ ', paste0('\`', xs, '\`', collapse = ' + ')))
model <- lm(formula, data = frame)
tab <- summary(model)
f <- tab$fstatistic[1]; df1 <- tab$fstatistic[2]; df2 <- tab$fstatistic[3]
p <- pf(f, df1, df2, lower.tail = FALSE)
emit('ols', tab$r.squared, p, df2, tab$r.squared, nrow(frame))`
  }
  return `emit('unsupported', NA, NA)`
}

export function generateRScript(spec: ResolvedStatsSpec): string {
  return `${R_HEADER}
${rBody(spec)}
`
}

function spssName(index: number): string {
  return `V${index + 1}`
}

export function generateSpssSyntax(spec: ResolvedStatsSpec): string {
  const names: string[] = []
  if (spec.groupColumn) names.push(spec.groupColumn)
  if (spec.valueColumn) names.push(spec.valueColumn)
  if (spec.yColumn) names.push(spec.yColumn)
  for (const name of spec.xColumns ?? []) names.push(name)
  for (const name of spec.correlationColumns ?? []) names.push(name)
  for (const name of spec.numericColumns ?? []) names.push(name)
  const unique = Array.from(new Set(names))
  const varName = new Map(unique.map((name, index) => [name, spssName(index)]))
  const labelLines = unique.map((name) => `  /${varName.get(name)} '${name.replace(/'/g, "''")}'`).join('\n')
  const rename = unique
    .map((name) => `  /RENAME (${varName.get(name)}) (${varName.get(name)} = ${varName.get(name)})`)
    .join('\n')

  const header = `* 由 SciArk 生成的复核语法。先在 SPSS 中导入导出的 CSV，确认变量顺序与下方标签一致。\nGET DATA /TYPE=TXT /FILE='sciark_export.csv' /DELIMITERS=',' /QUALIFIER='"' /ARRANGEMENT=DELIMITED /FIRSTCASE=2 /VARIABLES=\n${unique
    .map((name) => `  ${varName.get(name)} F8.3`)
    .join('\n')}.\n\nVARIABLE LABELS\n${labelLines}.\n${rename ? rename + '.\n' : ''}`

  if (spec.kind === 'group-compare') {
    const group = varName.get(spec.groupColumn ?? '')
    const value = varName.get(spec.valueColumn ?? '')
    return `${header}
* 组间比较：先看 Levene，再决定 t 检验或 Mann-Whitney。\nT-TEST GROUPS=${group}(1 2) /VARIABLES=${value} /CRITERIA=CI(.95) /MISSING=ANALYSIS.\nONEWAY ${value} BY ${group} /STATISTICS DESCRIPTIVES HOMOGENEITY /MISSING ANALYSIS.\n* 若方差不齐：使用 Welch 结果或非参数检验。\nNPAR TESTS /MANN-WHITNEY=${value} BY ${group} /MISSING ANALYSIS.`
  }
  if (spec.kind === 'correlation') {
    const vars = (spec.correlationColumns ?? []).map((name) => varName.get(name)).join(' ')
    return `${header}
* 相关矩阵；method 决定使用 Pearson 或 Spearman。\nCORRELATIONS /VARIABLES=${vars} /PRINT=TWOTAIL NOSIG /MISSING=PAIRWISE.\nNONPAR CORR /VARIABLES=${vars} /PRINT=SPEARMAN TWOTAIL NOSIG /MISSING=PAIRWISE.`
  }
  if (spec.kind === 'regression') {
    const y = varName.get(spec.yColumn ?? '')
    const xs = (spec.xColumns ?? []).map((name) => varName.get(name)).join(' ')
    return `${header}
* 线性回归；检查残差与共线性。\nREGRESSION /DESCRIPTIVES MEAN STDDEV CORR SIG N /MISSING LISTWISE /STATISTICS COEFF OUTS CI(95) R ANOVA /CRITERIA=PIN(.05) POUT(.10) /NOORIGIN /DEPENDENT ${y} /METHOD=ENTER ${xs} /RESIDUALS DURBIN /SAVE MAHAL.`
  }
  return `${header}
* 描述统计。\nDESCRIPTIVES VARIABLES=${(spec.numericColumns ?? []).map((name) => varName.get(name)).join(' ')} /STATISTICS=MEAN STDDEV MIN MAX SEMEAN.`
}

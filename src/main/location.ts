import type { GeoLocation } from '../shared/types'

interface ProviderResult {
  latitude?: number
  longitude?: number
  city?: string
  region?: string
  country?: string
  country_name?: string
  country_code?: string
  success?: boolean
}

let cached: { value: GeoLocation | null; at: number } | null = null
let inflight: Promise<GeoLocation | null> | null = null

function clean(value: unknown): string {
  return typeof value === 'string' ? value.trim() : ''
}

function toLocation(data: ProviderResult): GeoLocation | null {
  if (typeof data.latitude !== 'number' || typeof data.longitude !== 'number') return null
  if (!Number.isFinite(data.latitude) || !Number.isFinite(data.longitude)) return null
  const city = clean(data.city)
  const region = clean(data.region)
  const country = clean(data.country) || clean(data.country_name) || clean(data.country_code)
  const label = [city, region, country].filter(Boolean).join(' · ') || 'APPROXIMATE LOCATION'
  return {
    latitude: data.latitude,
    longitude: data.longitude,
    city,
    region,
    country,
    label,
    source: 'ip'
  }
}

async function fetchJson(url: string): Promise<ProviderResult | null> {
  const response = await fetch(url, {
    headers: {
      accept: 'application/json',
      'user-agent': 'SciArk/2.1 location lookup'
    },
    signal: AbortSignal.timeout(4500)
  })
  if (!response.ok) return null
  return (await response.json()) as ProviderResult
}

async function lookup(): Promise<GeoLocation | null> {
  const providers = ['https://ipwho.is/', 'https://ipapi.co/json/']
  for (const url of providers) {
    try {
      const data = await fetchJson(url)
      if (!data) continue
      if (url.includes('ipapi') && data.success === false) continue
      const location = toLocation(data)
      if (location) return location
    } catch {
      // Try the next provider; the UI falls back to LOCAL.
    }
  }
  return null
}

export function approximateLocation(): Promise<GeoLocation | null> {
  if (cached && Date.now() - cached.at < 6 * 60 * 60 * 1000) {
    return Promise.resolve(cached.value)
  }
  if (inflight) return inflight
  inflight = lookup()
    .then((value) => {
      cached = { value, at: Date.now() }
      return value
    })
    .catch(() => {
      cached = { value: null, at: Date.now() }
      return null
    })
    .finally(() => {
      inflight = null
    })
  return inflight
}

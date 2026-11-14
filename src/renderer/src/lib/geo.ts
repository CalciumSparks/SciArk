import { useEffect, useState } from 'react'
import type { GeoLocation } from '@shared/types'
import { getAPI } from '@/lib/api'

let cached: GeoLocation | null | undefined
let pending: Promise<GeoLocation | null> | null = null

function deviceLocation(): Promise<GeoLocation | null> {
  if (typeof navigator === 'undefined' || !navigator.geolocation) return Promise.resolve(null)
  return new Promise((resolve) => {
    navigator.geolocation.getCurrentPosition(
      (position) => {
        resolve({
          latitude: position.coords.latitude,
          longitude: position.coords.longitude,
          city: '',
          region: '',
          country: '',
          label: '当前设备位置',
          source: 'gps'
        })
      },
      () => resolve(null),
      { enableHighAccuracy: false, timeout: 5000, maximumAge: 300000 }
    )
  })
}

function load(): Promise<GeoLocation | null> {
  if (cached !== undefined) return Promise.resolve(cached)
  if (!pending) {
    pending = deviceLocation()
      .then((gps) => gps ?? getAPI().app.location())
      .then((value) => {
        cached = value
        return value
      })
      .catch(() => {
        cached = null
        return null
      })
      .finally(() => {
        pending = null
      })
  }
  return pending
}

export function useGeoLocation(): GeoLocation | null {
  const [geo, setGeo] = useState<GeoLocation | null>(cached ?? null)
  useEffect(() => {
    let alive = true
    void load().then((value) => {
      if (alive) setGeo(value)
    })
    return () => {
      alive = false
    }
  }, [])
  return geo
}

function coordinate(value: number, positive: string, negative: string): string {
  const direction = value >= 0 ? positive : negative
  return `${Math.abs(value).toFixed(2)}°${direction}`
}

export function formatCoordinates(geo: GeoLocation | null): string {
  if (!geo) return 'LOCAL · POSITION UNAVAILABLE'
  return `${coordinate(geo.latitude, 'N', 'S')} · ${coordinate(geo.longitude, 'E', 'W')}`
}

export function formatPlace(geo: GeoLocation | null): string {
  if (!geo) return 'LOCAL'
  return geo.label ? geo.label.toUpperCase() : 'LOCAL'
}

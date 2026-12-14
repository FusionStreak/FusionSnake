import type { RatingPointRecord } from './types'

/** Split one series' points into chart segments at season boundaries. */
export function seasonSegments(points: RatingPointRecord[]): RatingPointRecord[][] {
  const segments: RatingPointRecord[][] = []
  for (const p of points) {
    const last = segments.at(-1)
    if (last && last[0].season_id === p.season_id) last.push(p)
    else segments.push([p])
  }
  return segments
}

/** Indices where params_hash differs from the previous known (non-null) hash. */
export function paramsChanges(points: RatingPointRecord[]): number[] {
  const out: number[] = []
  let known: string | null = null
  points.forEach((p, i) => {
    if (p.params_hash === null) return
    if (known !== null && p.params_hash !== known) out.push(i)
    known = p.params_hash
  })
  return out
}

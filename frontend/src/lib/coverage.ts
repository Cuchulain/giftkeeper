// Sorting of the season coverage matrix (people × events) by readiness.
import type { SeasonOverview } from './types';

export type CoverageSort = 'default' | 'least_ready' | 'most_ready';
export const COVERAGE_SORTS: readonly CoverageSort[] = ['default', 'least_ready', 'most_ready'];

type Row = SeasonOverview['rows'][number];

interface Readiness {
  /** Events the person is assigned to without any gift. */
  missing: number;
  ready: number;
  total: number;
}

export function readiness(row: Row): Readiness {
  let missing = 0;
  let ready = 0;
  let total = 0;
  for (const c of Object.values(row.cells)) {
    if (c.state === 'no_gifts') missing++;
    ready += c.ready;
    total += c.total;
  }
  return { missing, ready, total };
}

/** Negative when `a` is less ready than `b`. Ratios are compared by cross-multiplication (integers only). */
function compareReadiness(a: Readiness, b: Readiness): number {
  if (a.missing !== b.missing) return b.missing - a.missing;
  // No counted gifts and nothing missing: nothing left to prepare, treat as fully ready.
  const [ar, at] = a.total === 0 ? [1, 1] : [a.ready, a.total];
  const [br, bt] = b.total === 0 ? [1, 1] : [b.ready, b.total];
  const ratio = ar * bt - br * at;
  if (ratio !== 0) return ratio;
  return b.total - b.ready - (a.total - a.ready);
}

/**
 * Rows in the requested order. `default` keeps the server order (group, name), which also breaks ties
 * (the sort is stable). The viewer's own person always goes last: its counts include only gifts the viewer
 * may see, so ranking it would hint at hidden surprises.
 */
export function sortCoverageRows(rows: readonly Row[], sort: CoverageSort): Row[] {
  if (sort === 'default') return [...rows];
  const dir = sort === 'least_ready' ? 1 : -1;
  const info = new Map(rows.map((r) => [r.person_id, readiness(r)]));
  return [...rows].sort((a, b) => {
    if (a.is_self !== b.is_self) return a.is_self ? 1 : -1;
    if (a.is_self) return 0;
    return dir * compareReadiness(info.get(a.person_id) as Readiness, info.get(b.person_id) as Readiness);
  });
}

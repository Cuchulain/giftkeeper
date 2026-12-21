import { describe, expect, it } from 'vitest';
import { sortCoverageRows } from './coverage';
import type { CellState, OverviewCell, SeasonOverview } from './types';

type Row = SeasonOverview['rows'][number];

const cell = (state: CellState, ready = 0, total = 0): OverviewCell => ({
  state,
  assigned: state !== 'not_assigned',
  ready,
  total,
  spent: 0,
  budget: null,
  gift_ids: []
});

const row = (person_id: string, cells: OverviewCell[], is_self = false): Row => ({
  person_id,
  is_self,
  cells: Object.fromEntries(cells.map((c, i) => [`e${i}`, c])),
  total: 0
});

const order = (rows: Row[]) => rows.map((r) => r.person_id);

// Server order (group, name): done, half, missing, tie1, tie2, self, quarter.
const rows: Row[] = [
  row('done', [cell('done', 2, 2), cell('done', 1, 1)]),
  row('half', [cell('in_progress', 1, 2), cell('done', 1, 1), cell('in_progress', 0, 1)]),
  row('missing', [cell('no_gifts'), cell('done', 3, 3)]),
  row('tie1', [cell('in_progress', 1, 2)]),
  row('tie2', [cell('in_progress', 2, 4)]),
  row('self', [cell('self', 0, 1)], true),
  row('quarter', [cell('in_progress', 1, 4), cell('not_assigned')])
];

describe('sortCoverageRows', () => {
  it('keeps the server order by default', () => {
    expect(order(sortCoverageRows(rows, 'default'))).toEqual(order(rows));
  });

  it('puts people with an event without any gift first, then the lowest share of ready gifts', () => {
    // half = 2/4 and tie1 = 1/2 tie on ratio; half has more unprepared gifts (2 vs 1); tie2 = 2/4 equals half
    // on everything and keeps its server position after half.
    expect(order(sortCoverageRows(rows, 'least_ready'))).toEqual(['missing', 'quarter', 'half', 'tie2', 'tie1', 'done', 'self']);
  });

  it('reverses readiness for most ready first, keeping ties in server order and the own person last', () => {
    expect(order(sortCoverageRows(rows, 'most_ready'))).toEqual(['done', 'tie1', 'half', 'tie2', 'quarter', 'missing', 'self']);
  });

  it('does not mutate the input', () => {
    const before = order(rows);
    sortCoverageRows(rows, 'least_ready');
    expect(order(rows)).toEqual(before);
  });
});

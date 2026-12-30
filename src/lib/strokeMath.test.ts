import { describe, expect, it } from 'vitest';
import {
  evaluateUserStrokeLocal,
  hanziMedianToScreen,
  inkPressure,
  resamplePolyline,
  type Point2D,
} from './strokeMath';

describe('strokeMath offline calligraphy evaluator', () => {
  it('transforms Make Me a Hanzi glyph y-coordinates into top-left 1024 screen space', () => {
    const screen = hanziMedianToScreen([
      [231, 767],
      [340, 680],
    ]);
    expect(screen).toEqual([
      [231, 133],
      [340, 220],
    ]);
  });

  it('resamples polylines into equidistant arc-length points', () => {
    const pts = resamplePolyline(
      [
        [0, 0],
        [100, 0],
      ],
      5,
    );
    expect(pts).toHaveLength(5);
    expect(pts[0]).toEqual([0, 0]);
    expect(pts[2][0]).toBeCloseTo(50, 4);
    expect(pts[4]).toEqual([100, 0]);
  });

  it('accepts a clean left-to-right horizontal stroke and flags reversed right-to-left strokes', () => {
    const expectedGlyph: Point2D[] = [
      [140, 450],
      [512, 462],
      [880, 474],
    ];

    const forwardUser: Point2D[] = [
      [150, 452],
      [510, 440],
      [865, 428],
    ];
    const good = evaluateUserStrokeLocal(forwardUser, expectedGlyph);
    expect(good.accepted).toBe(true);
    expect(good.is_reversed).toBe(false);
    expect(good.score).toBeGreaterThan(0.75);

    const reversedUser: Point2D[] = [
      [865, 428],
      [510, 440],
      [150, 452],
    ];
    const bad = evaluateUserStrokeLocal(reversedUser, expectedGlyph);
    expect(bad.accepted).toBe(false);
    expect(bad.is_reversed).toBe(true);
  });

  it('rejects strokes drawn in the wrong quadrant of the Mizige grid', () => {
    const topDotGlyph: Point2D[] = [
      [231, 767],
      [311, 720],
      [340, 680],
    ];
    const bottomRightUser: Point2D[] = [
      [520, 560],
      [740, 760],
      [910, 860],
    ];
    const res = evaluateUserStrokeLocal(bottomRightUser, topDotGlyph);
    expect(res.accepted).toBe(false);
  });

  it('ignores finger pressure and clamps stylus pressure', () => {
    expect(inkPressure('touch', 2.4)).toBe(0.5);
    expect(inkPressure('mouse', 0.5)).toBe(0.5);
    expect(inkPressure('pen', 0.3)).toBe(0.3);
    expect(inkPressure('pen', 2.4)).toBe(1);
    expect(inkPressure('pen', 0)).toBe(0.5);
  });
});

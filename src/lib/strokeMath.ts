import type { StrokeEvaluation } from './types';

export type Point2D = [number, number];

/**
 * Converts Make Me a Hanzi glyph-space median points ([x, y_glyph])
 * to top-left screen-space 1024x1024 coordinates ([x, 900 - y_glyph]).
 */
export function hanziMedianToScreen(medianGlyph: Point2D[]): Point2D[] {
  return medianGlyph.map(([x, y]) => [x, 900 - y]);
}

/**
 * Brush pressure in 0..1. Only a stylus measures it: phones report arbitrary
 * finger values (even above 1), so 0.5 tells the brush to vary by speed instead.
 */
export function inkPressure(pointerType: string, pressure: number): number {
  return pointerType === 'pen' && pressure > 0 ? Math.min(pressure, 1) : 0.5;
}

export function distance2D(a: Point2D, b: Point2D): number {
  return Math.hypot(a[0] - b[0], a[1] - b[1]);
}

export function polylineLength(pts: Point2D[]): number {
  let len = 0;
  for (let i = 1; i < pts.length; i++) {
    len += distance2D(pts[i - 1], pts[i]);
  }
  return len;
}

export function resamplePolyline(pts: Point2D[], count: number): Point2D[] {
  if (pts.length === 0 || count <= 0) return [];
  if (pts.length === 1 || count === 1) {
    return Array.from({ length: count }, () => [pts[0][0], pts[0][1]]);
  }
  const total = polylineLength(pts);
  if (total < 1e-5) {
    return Array.from({ length: count }, () => [pts[0][0], pts[0][1]]);
  }

  const step = total / (count - 1);
  const out: Point2D[] = [[pts[0][0], pts[0][1]]];
  let acc = 0;
  let segIdx = 0;
  let segStart: Point2D = [pts[0][0], pts[0][1]];

  while (out.length < count - 1 && segIdx < pts.length - 1) {
    const segEnd = pts[segIdx + 1];
    const segLen = distance2D(segStart, segEnd);
    if (acc + segLen >= step) {
      const t = (step - acc) / Math.max(segLen, 1e-9);
      const nextPt: Point2D = [
        segStart[0] + t * (segEnd[0] - segStart[0]),
        segStart[1] + t * (segEnd[1] - segStart[1]),
      ];
      out.push(nextPt);
      segStart = nextPt;
      acc = 0;
    } else {
      acc += segLen;
      segIdx += 1;
      segStart = pts[segIdx];
    }
  }

  const last = pts[pts.length - 1];
  while (out.length < count) {
    out.push([last[0], last[1]]);
  }
  return out;
}

function averageTangentCosine(a: Point2D[], b: Point2D[]): number {
  const n = Math.min(a.length, b.length) - 1;
  if (n <= 0) return 1;
  let sum = 0;
  let valid = 0;
  for (let i = 0; i < n; i++) {
    const ax = a[i + 1][0] - a[i][0];
    const ay = a[i + 1][1] - a[i][1];
    const bx = b[i + 1][0] - b[i][0];
    const by = b[i + 1][1] - b[i][1];
    const ma = Math.hypot(ax, ay);
    const mb = Math.hypot(bx, by);
    if (ma > 1e-5 && mb > 1e-5) {
      sum += (ax * bx + ay * by) / (ma * mb);
      valid += 1;
    }
  }
  return valid === 0 ? 1 : sum / valid;
}

/**
 * Instant sub-millisecond offline stroke evaluator mirroring `sinodeck-core::strokes::evaluate_user_stroke`.
 * `userScreen1024` is in `0..1024 x 0..1024` canvas coordinates; `expectedGlyphMedian` is Make Me a Hanzi median.
 */
export function evaluateUserStrokeLocal(
  userScreen1024: Point2D[],
  expectedGlyphMedian: Point2D[],
): StrokeEvaluation {
  if (userScreen1024.length < 2 || expectedGlyphMedian.length < 2) {
    return {
      accepted: false,
      score: 0,
      is_reversed: false,
      feedback: 'Draw a complete stroke across the grid.',
    };
  }

  const expectedScreen = hanziMedianToScreen(expectedGlyphMedian);
  const userLen = polylineLength(userScreen1024);
  const expectedLen = polylineLength(expectedScreen);

  const minLen = Math.min(95, Math.max(24, expectedLen * 0.3));
  if (userLen < minLen) {
    return {
      accepted: false,
      score: 0.1,
      is_reversed: false,
      feedback: 'Stroke is too short.',
    };
  }

  const N = 24;
  const u = resamplePolyline(userScreen1024, N);
  const e = resamplePolyline(expectedScreen, N);

  const tangentCos = averageTangentCosine(u, e);
  const startDist = distance2D(u[0], e[0]);
  const endDist = distance2D(u[N - 1], e[N - 1]);
  const revStartDist = distance2D(u[0], e[N - 1]);
  const revEndDist = distance2D(u[N - 1], e[0]);

  if (
    tangentCos < -0.15 &&
    revStartDist + revEndDist < (startDist + endDist) * 0.85
  ) {
    return {
      accepted: false,
      score: 0.15,
      is_reversed: true,
      feedback: 'Reversed direction — start from the stroke origin.',
    };
  }

  let distSum = 0;
  for (let i = 0; i < N; i++) {
    distSum += distance2D(u[i], e[i]);
  }
  const avgPosDist = distSum / N;

  const lenRatio = Math.min(4, Math.max(0.1, userLen / Math.max(expectedLen, 40)));
  const lenOk = lenRatio >= 0.38 && lenRatio <= 2.45;

  const endpointLimit = expectedLen < 160 ? 255 : 275;
  const avgLimit = expectedLen < 160 ? 220 : 235;

  const accepted =
    tangentCos >= 0.3 &&
    startDist <= endpointLimit &&
    endDist <= endpointLimit * 1.12 &&
    avgPosDist <= avgLimit &&
    lenOk;

  const rawScore =
    Math.min(1, Math.max(0, 1 - avgPosDist / 360)) * 0.65 +
    Math.min(1, Math.max(0, (tangentCos + 1) / 2)) * 0.35;

  let feedback = 'Not quite that stroke — check stroke order.';
  if (accepted) {
    feedback = rawScore > 0.84 ? 'Crisp stroke!' : 'Good stroke.';
  } else if (startDist > endpointLimit) {
    feedback = 'Start closer to the stroke beginning.';
  } else if (tangentCos < 0.3) {
    feedback = 'Check the stroke angle or turn.';
  } else if (!lenOk) {
    feedback = 'Adjust stroke length to match character balance.';
  }

  return {
    accepted,
    score: Math.round(rawScore * 100) / 100,
    is_reversed: false,
    feedback,
  };
}

import { describe, expect, it } from 'vitest';
import {
  formatDecomposition,
  localizeStrokeFeedback,
  resolveMeanings,
} from './i18n';

describe('Thai language localization & decomposition utilities', () => {
  it('prioritizes Thai meanings when ui_language is th and falls back gracefully', () => {
    const both = resolveMeanings(['library'], ['ห้องสมุด'], 'th');
    expect(both.primary).toEqual(['ห้องสมุด']);
    expect(both.secondary).toEqual(['library']);

    const fallback = resolveMeanings(['calligraphy'], [], 'th');
    expect(fallback.primary).toEqual(['calligraphy']);
    expect(fallback.secondary).toEqual([]);
  });

  it('formats character structures into readable Thai and English labels without IDS tofu', () => {
    expect(formatDecomposition('LR:亻+尔', 'th')).toBe('ซ้าย–ขวา (亻+尔)');
    expect(formatDecomposition('TB:宀+子', 'en')).toBe('Top–Bottom (宀+子)');
    expect(formatDecomposition('⿰氵又', 'th')).toBe('ซ้าย–ขวา (氵+又)');
  });

  it('translates stroke grading feedback into idiomatic Thai', () => {
    expect(
      localizeStrokeFeedback('Reversed direction', true, false, 0.1, 'th'),
    ).toContain('ทิศทางขีดย้อนกลับ');
    expect(
      localizeStrokeFeedback('Crisp stroke!', false, true, 0.92, 'th'),
    ).toBe('ลายเส้นคมชัดมาก!');
  });
});

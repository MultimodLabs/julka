import { describe, expect, it } from 'vitest';
import { ago } from './ago.js';

const now = new Date('2026-12-12T10:00:00Z');

describe('ago', () => {
  it('counts minutes for what just happened', () => {
    expect(ago('2026-12-12T09:55:00Z', now)).toBe('5 minutes ago');
  });

  it('counts hours within a day', () => {
    expect(ago('2026-12-12T07:00:00Z', now)).toBe('3 hours ago');
  });

  it('counts days within a month', () => {
    expect(ago('2026-12-09T10:00:00Z', now)).toBe('3 days ago');
  });

  it('counts months within a year', () => {
    expect(ago('2026-09-01T10:00:00Z', now)).toBe('3 months ago');
  });

  it('counts years beyond', () => {
    expect(ago('2024-11-01T10:00:00Z', now)).toBe('2 years ago');
  });

  it('treats a moment slightly ahead of the clock as now', () => {
    expect(ago('2026-12-12T10:02:00Z', now)).toBe('this minute');
  });

  it('says last year for almost a year', () => {
    expect(ago('2025-12-15T10:00:00Z', now)).toBe('last year');
  });
});

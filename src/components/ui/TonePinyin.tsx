import type { PinyinToken } from '../../lib/types';

interface TonePinyinProps {
  tokens: PinyinToken[];
  fallbackText?: string;
  toneColors?: boolean;
  sizeClass?: string;
}

const TONE_VARS: Record<number, string> = {
  1: 'var(--tone-1)',
  2: 'var(--tone-2)',
  3: 'var(--tone-3)',
  4: 'var(--tone-4)',
  5: 'var(--tone-5)',
};

export function TonePinyin({
  tokens,
  fallbackText,
  toneColors = true,
  sizeClass = 'text-lg',
}: TonePinyinProps) {
  if (!tokens || tokens.length === 0) {
    return (
      <span
        className={`font-medium tracking-wide ${sizeClass}`}
        style={{ color: 'var(--ink-secondary)' }}
      >
        {fallbackText || ''}
      </span>
    );
  }

  return (
    <span className={`inline-flex flex-wrap items-baseline gap-x-1.5 gap-y-0.5 font-medium ${sizeClass}`}>
      {tokens.map((tok, idx) => (
        <span
          key={`${tok.raw}-${idx}`}
          style={{
            color: toneColors
              ? TONE_VARS[tok.tone] || 'var(--ink-primary)'
              : 'var(--ink-primary)',
          }}
          title={`Tone ${tok.tone === 5 ? 'neutral' : tok.tone}`}
        >
          {tok.display}
        </span>
      ))}
    </span>
  );
}

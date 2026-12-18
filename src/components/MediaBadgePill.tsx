import { getBadgeTone } from '../utils/format';

interface MediaBadgePillProps {
  label: string;
  size?: 'xs' | 'sm';
}

export function MediaBadgePill({ label, size = 'xs' }: MediaBadgePillProps) {
  const tone = getBadgeTone(label);
  const sizing =
    size === 'sm'
      ? 'px-2 py-0.5 text-[11px] tracking-[0.06em]'
      : 'px-1.5 py-[2px] text-[10px] tracking-[0.05em]';

  return (
    <span
      className={`inline-flex items-center rounded border font-mono font-semibold uppercase leading-none ${sizing} ${tone}`}
    >
      {label}
    </span>
  );
}

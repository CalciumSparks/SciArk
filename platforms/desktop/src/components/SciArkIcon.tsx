import iconsSpec from '../../../shared/icons.json';

type IconMap = Record<string, string[]>;
const icons: IconMap = (iconsSpec as unknown as { icons: IconMap }).icons;

export type SciArkIconName = keyof typeof icons;

export function SciArkIcon({
  name,
  className = 'w-4 h-4',
}: {
  name: string;
  className?: string;
}) {
  const paths = icons[name] ?? icons.compass ?? [];
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      {paths.map((d, idx) => (
        <path key={idx} d={d} />
      ))}
    </svg>
  );
}

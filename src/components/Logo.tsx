export function Logo({ size }: { size: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 200 200" aria-hidden="true">
      <rect width="200" height="200" rx="40" fill="var(--ink)" />
      <path
        d="M62 110 L140 70 M62 110 L150 140"
        stroke="var(--lilac)"
        strokeWidth="12"
        strokeLinecap="round"
      />
      <circle cx="62" cy="110" r="30" fill="var(--pistachio)" />
      <circle cx="140" cy="70" r="20" fill="var(--rose)" />
      <circle cx="150" cy="140" r="14" fill="var(--cream)" />
    </svg>
  );
}

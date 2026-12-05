/** Mirrors `platform::is_within`: Windows paths ignore case. */
export function isWithin(path: string, root: string): boolean {
  const base = root.replace(/\\+$/, "").toLowerCase();
  const full = path.toLowerCase();
  return full === base || full.startsWith(`${base}\\`);
}

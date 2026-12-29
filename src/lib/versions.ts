const numbers = (text: string) => (text.match(/\d+/g) ?? []).map(Number)

/** Whether the second version is higher: `1.10` than `1.9`. The same rule as in crates/core/src/mods/database.rs. */
export function isNewer(have: string, offered: string): boolean {
  const [a, b] = [numbers(have), numbers(offered)]
  if (!a.length || !b.length) return false
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const difference = (b[i] ?? 0) - (a[i] ?? 0)
    if (difference) return difference > 0
  }
  return false
}

const nf = (digits: number) =>
  new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 0, maximumFractionDigits: digits });

/** Formata uma nota no padrão brasileiro (7,5). */
export function formatScore(value: number | null | undefined): string {
  return value == null ? "" : nf(2).format(value);
}

export function formatPercent(value: number | null | undefined): string {
  return value == null ? "—" : `${nf(1).format(value * 100)}%`;
}

/**
 * Lê um número digitado aceitando vírgula ou ponto.
 * Vazio → null; inválido → undefined.
 */
export function parseNumber(raw: string): number | null | undefined {
  const s = raw.trim().replace(",", ".");
  if (s === "") return null;
  const n = Number(s);
  return Number.isFinite(n) ? n : undefined;
}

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

/** Abreviações das disciplinas mais comuns da rede estadual. */
const ABBREVIATIONS: Record<string, string> = {
  "LINGUA PORTUGUESA": "Port.",
  "LINGUA INGLESA": "Inglês",
  MATEMATICA: "Mat.",
  "EDUCACAO FISICA": "Ed. Fís.",
  HISTORIA: "Hist.",
  GEOGRAFIA: "Geo.",
  CIENCIAS: "Ciên.",
  BIOLOGIA: "Bio.",
  FISICA: "Fís.",
  QUIMICA: "Quím.",
  ARTE: "Arte",
  FILOSOFIA: "Filo.",
  SOCIOLOGIA: "Socio.",
  "PROJETO DE VIDA": "P. Vida",
  "REDACAO E LEITURA": "Redação",
  "ORIENTACAO DE ESTUDO - LINGUA PORTUGUESA": "OE Port.",
  "ORIENTACAO DE ESTUDO - MATEMATICA": "OE Mat.",
};

const STOPWORDS = new Set(["DE", "DA", "DO", "DAS", "DOS", "E"]);

function normalizeKey(name: string): string {
  return name
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toUpperCase()
    .replace(/[–—]/g, "-")
    .replace(/\s*-\s*/g, " - ")
    .replace(/\s+/g, " ")
    .trim();
}

/** Nome curto para o cabeçalho de colunas (o nome completo vai no title). */
export function abbreviate(name: string): string {
  const key = normalizeKey(name);
  if (ABBREVIATIONS[key]) return ABBREVIATIONS[key];
  const words = key.split(/[\s-]+/).filter((w) => w && !STOPWORDS.has(w));
  if (words.length === 1) {
    const w = words[0]!;
    return w.length <= 6 ? w[0] + w.slice(1).toLowerCase() : `${w[0]}${w.slice(1, 4).toLowerCase()}.`;
  }
  return words.map((w) => w[0]).join("");
}

/** Cor de uma nota: vermelho abaixo da média de aprovação, azul a partir dela. */
export function gradeTone(score: number | null | undefined, passing: number): string {
  if (score == null) return "text-slate-300";
  return score < passing ? "bg-rose-50 font-semibold text-rose-700 ring-1 ring-rose-200" : "text-blue-700";
}

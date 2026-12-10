import { useEffect, useState } from "react";
import { Check } from "lucide-react";
import type { AttendanceScope } from "../bindings/AttendanceScope";
import type { GradingRules } from "../bindings/GradingRules";
import type { ResitFormula } from "../bindings/ResitFormula";
import type { Rounding } from "../bindings/Rounding";
import { parseNumber } from "../lib/format";
import { Field, Select, buttonClass, inputClass } from "./Modal";

type RoundingKey = "none" | "0" | "1" | "2" | "half";

const roundingOptions: { key: RoundingKey; label: string; value: Rounding }[] = [
  { key: "1", label: "1 casa decimal (6,4)", value: { kind: "decimals", places: 1 } },
  { key: "2", label: "2 casas decimais (6,37)", value: { kind: "decimals", places: 2 } },
  { key: "0", label: "Número inteiro (6)", value: { kind: "decimals", places: 0 } },
  { key: "half", label: "Meio ponto (6,5)", value: { kind: "nearestHalf" } },
  { key: "none", label: "Sem arredondamento", value: { kind: "none" } },
];

function roundingKey(r: Rounding): RoundingKey {
  if (r.kind === "decimals") return String(Math.min(r.places, 2)) as RoundingKey;
  return r.kind === "nearestHalf" ? "half" : "none";
}

/** Valores do formulário como texto, para permitir digitar "7," sem brigar com o input. */
type Form = {
  maxScore: string;
  passingAverage: string;
  minAttendance: string;
  attendanceScope: AttendanceScope;
  rounding: RoundingKey;
  resitEnabled: boolean;
  resitMin: string;
  resitPassing: string;
  resitFormula: ResitFormula;
};

const str = (n: number) => String(n).replace(".", ",");

function toForm(r: GradingRules): Form {
  const resit = r.resit.kind === "enabled" ? r.resit : null;
  return {
    maxScore: str(r.maxScore),
    passingAverage: str(r.passingAverage),
    minAttendance: str(Math.round(r.minAttendance * 1000) / 10),
    attendanceScope: r.attendanceScope,
    rounding: roundingKey(r.rounding),
    resitEnabled: !!resit,
    resitMin: str(resit?.minAverage ?? 4),
    resitPassing: str(resit?.passingAverage ?? 5),
    resitFormula: resit?.formula ?? "averageWithResit",
  };
}

function fromForm(f: Form): GradingRules | string {
  const n = (s: string, label: string) => {
    const v = parseNumber(s);
    if (v == null) throw `${label}: digite um número.`;
    return v;
  };
  try {
    return {
      maxScore: n(f.maxScore, "Nota máxima"),
      passingAverage: n(f.passingAverage, "Média para aprovação"),
      minAttendance: n(f.minAttendance, "Frequência mínima") / 100,
      attendanceScope: f.attendanceScope,
      rounding: roundingOptions.find((o) => o.key === f.rounding)!.value,
      resit: f.resitEnabled
        ? {
            kind: "enabled",
            minAverage: n(f.resitMin, "Média mínima para recuperação"),
            passingAverage: n(f.resitPassing, "Média após recuperação"),
            formula: f.resitFormula,
          }
        : { kind: "disabled" },
    };
  } catch (e) {
    return String(e);
  }
}

export function RulesView({
  rules,
  onSave,
}: {
  rules: GradingRules;
  onSave: (rules: GradingRules) => Promise<void>;
}) {
  const [form, setForm] = useState(() => toForm(rules));
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => setForm(toForm(rules)), [rules]);

  const set = <K extends keyof Form>(key: K, value: Form[K]) => {
    setForm((f) => ({ ...f, [key]: value }));
    setSaved(false);
  };

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    const parsed = fromForm(form);
    if (typeof parsed === "string") return setError(parsed);
    setError(null);
    try {
      await onSave(parsed);
      setSaved(true);
    } catch (err) {
      setError(String(err));
    }
  }

  return (
    <div className="h-full overflow-auto">
      <header className="border-b border-slate-200 bg-white px-8 py-6">
        <h1 className="text-2xl font-semibold tracking-tight text-slate-900">Regras de avaliação</h1>
        <p className="mt-1 text-sm text-slate-500">
          Valem para todas as disciplinas. Mudanças recalculam médias e situações na hora.
        </p>
      </header>

      <form onSubmit={submit} className="max-w-2xl space-y-6 px-8 py-6">
        <Section title="Notas">
          <div className="grid grid-cols-2 gap-4">
            <Field label="Nota máxima">
              <input className={inputClass} value={form.maxScore} onChange={(e) => set("maxScore", e.target.value)} />
            </Field>
            <Field label="Média para aprovação">
              <input
                className={inputClass}
                value={form.passingAverage}
                onChange={(e) => set("passingAverage", e.target.value)}
              />
            </Field>
          </div>
          <Field label="Arredondamento da média">
            <Select
              value={form.rounding}
              onChange={(e) => set("rounding", e.target.value as RoundingKey)}
            >
              {roundingOptions.map((o) => (
                <option key={o.key} value={o.key}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
        </Section>

        <Section title="Frequência">
          <Field label="Frequência mínima (%)" hint="A LDB exige 75% no ensino básico.">
            <input
              className={inputClass}
              value={form.minAttendance}
              onChange={(e) => set("minAttendance", e.target.value)}
            />
          </Field>
          <Field label="A frequência mínima vale para">
            <Select
              value={form.attendanceScope}
              onChange={(e) => set("attendanceScope", e.target.value as AttendanceScope)}
            >
              <option value="overall">O total de aulas do aluno (todas as disciplinas)</option>
              <option value="perSubject">Cada disciplina separadamente</option>
            </Select>
          </Field>
        </Section>

        <Section
          title="Recuperação"
          action={
            <label className="flex items-center gap-2 text-sm text-slate-600">
              <input
                type="checkbox"
                className="h-4 w-4 accent-brand-600"
                checked={form.resitEnabled}
                onChange={(e) => set("resitEnabled", e.target.checked)}
              />
              Habilitada
            </label>
          }
        >
          {form.resitEnabled ? (
            <>
              <div className="grid grid-cols-2 gap-4">
                <Field label="Média mínima para fazer recuperação">
                  <input className={inputClass} value={form.resitMin} onChange={(e) => set("resitMin", e.target.value)} />
                </Field>
                <Field label="Média final para aprovação">
                  <input
                    className={inputClass}
                    value={form.resitPassing}
                    onChange={(e) => set("resitPassing", e.target.value)}
                  />
                </Field>
              </div>
              <Field label="Cálculo da média final">
                <Select
                  value={form.resitFormula}
                  onChange={(e) => set("resitFormula", e.target.value as ResitFormula)}
                >
                  <option value="averageWithResit">(Média + Recuperação) ÷ 2</option>
                  <option value="replaceIfHigher">Recuperação substitui a média, se maior</option>
                </Select>
              </Field>
            </>
          ) : (
            <p className="text-sm text-slate-500">Abaixo da média de aprovação, o aluno reprova.</p>
          )}
        </Section>

        {error && (
          <div className="rounded-lg bg-rose-50 px-4 py-3 text-sm text-rose-700 ring-1 ring-rose-200">{error}</div>
        )}

        <div className="flex items-center gap-3">
          <button type="submit" className={buttonClass.primary}>
            Salvar regras
          </button>
          {saved && (
            <span className="flex items-center gap-1 text-sm text-emerald-600">
              <Check size={16} /> Salvo
            </span>
          )}
        </div>
      </form>
    </div>
  );
}

function Section({
  title,
  action,
  children,
}: {
  title: string;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="space-y-4 rounded-xl bg-white p-5 shadow-sm ring-1 ring-slate-200">
      <div className="flex items-center justify-between">
        <h2 className="font-semibold text-slate-900">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}

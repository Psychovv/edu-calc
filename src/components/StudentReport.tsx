import { useEffect, type ReactNode } from "react";
import { ChevronLeft, ChevronRight, Printer } from "lucide-react";
import type { ClassPanel } from "../bindings/ClassPanel";
import type { ClassPanelRow } from "../bindings/ClassPanelRow";
import type { CouncilDecision } from "../bindings/CouncilDecision";
import type { GradingRules } from "../bindings/GradingRules";
import type { SubjectCell } from "../bindings/SubjectCell";
import { formatPercent, formatScore, gradeTone } from "../lib/format";
import { Modal, buttonClass } from "./Modal";
import { PrintOnly } from "./PrintOnly";

type Props = {
  /** Alunos na ordem do painel, para navegar com ‹ › e as setas do teclado. */
  rows: ClassPanelRow[];
  index: number;
  panel: ClassPanel;
  rules: GradingRules;
  onNavigate: (index: number) => void;
  onDecision: (row: ClassPanelRow, decision: CouncilDecision | null) => void;
  onClose: () => void;
};

/** Boletim de um aluno para o conselho de classe: todas as disciplinas, bimestre a bimestre. */
export function StudentReport({ rows, index, panel, rules, onNavigate, onDecision, onClose }: Props) {
  const row = rows[index]!;
  const hasPrev = index > 0;
  const hasNext = index < rows.length - 1;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
      if (e.key === "ArrowLeft" && hasPrev) onNavigate(index - 1);
      if (e.key === "ArrowRight" && hasNext) onNavigate(index + 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [index, hasPrev, hasNext, onNavigate]);

  return (
    <>
      <Modal wide onClose={onClose} title={studentTitle(row)}>
        <div className="mb-4 flex items-center justify-between gap-3">
          <div className="flex items-center gap-1">
            <button className={buttonClass.ghost} disabled={!hasPrev} onClick={() => onNavigate(index - 1)}>
              <ChevronLeft size={16} /> Anterior
            </button>
            <span className="px-2 text-sm text-slate-500 tabular-nums">
              {index + 1} de {rows.length}
            </span>
            <button className={buttonClass.ghost} disabled={!hasNext} onClick={() => onNavigate(index + 1)}>
              Próximo <ChevronRight size={16} />
            </button>
          </div>
          <button className={buttonClass.secondary} onClick={() => window.print()}>
            <Printer size={15} /> Imprimir / salvar PDF
          </button>
        </div>
        <ReportSheet
          row={row}
          panel={panel}
          rules={rules}
          decision={
            row.active ? (
              <DecisionPicker value={row.decision} onChange={(d) => onDecision(row, d)} />
            ) : (
              <InactiveStatus status={row.status} />
            )
          }
        />
      </Modal>
      <PrintOnly>
        <PrintableReport row={row} panel={panel} rules={rules} />
      </PrintOnly>
    </>
  );
}

/** Boletim de um aluno para impressão: uma página A4 em pé. */
export function PrintableReport({ row, panel, rules }: { row: ClassPanelRow; panel: ClassPanel; rules: GradingRules }) {
  return (
    <section className="print-boletim">
      <h1 className="mb-1 text-lg font-semibold">{studentTitle(row)}</h1>
      <ReportSheet
        row={row}
        panel={panel}
        rules={rules}
        decision={row.active ? <DecisionText value={row.decision} /> : <InactiveStatus status={row.status} />}
      />
    </section>
  );
}

function studentTitle(row: ClassPanelRow): string {
  return row.number == null ? row.student.name : `Nº ${row.number} — ${row.student.name}`;
}

function ReportSheet({
  row,
  panel,
  rules,
  decision,
}: {
  row: ClassPanelRow;
  panel: ClassPanel;
  rules: GradingRules;
  decision: ReactNode;
}) {
  const s = row.summary;
  const passing = rules.passingAverage;
  const periods = panel.periods;
  // Só as disciplinas que o aluno cursa.
  const lines = panel.subjects
    .map((subject, i) => ({ subject, cell: row.cells[i]! }))
    .filter((l) => l.cell.outcome);
  const totals = periods.map((_, p) => periodTotals(lines.map((l) => l.cell), p));
  const anyPartial = lines.some((l) => !l.cell.outcome!.complete);

  return (
    <div>
      <p className="mb-4 text-sm text-slate-500">
        {[panel.class.name, panel.class.school, panel.class.year].filter(Boolean).join(" · ")}
        {row.student.ra && ` · RA ${row.student.ra}`}
        {row.status && ` · Situação: ${row.status}`}
      </p>

      <div className="mb-5 grid grid-cols-3 gap-3">
        <Box label="Matérias no vermelho" value={String(s.failing)} alert={s.failing > 0} />
        <Box
          label={row.attendanceSource === "estimated" ? "Frequência total (estimada)" : "Frequência anual"}
          value={formatPercent(s.attendance)}
          alert={s.lowAttendance}
          hint={`Mínimo: ${formatPercent(rules.minAttendance)}`}
        />
        <div className="rounded-xl bg-slate-50 px-4 py-3 ring-1 ring-slate-200">
          <div className="text-xs font-medium text-slate-500">Conceito final (conselho)</div>
          <div className="mt-1.5">{decision}</div>
        </div>
      </div>

      <div className="overflow-x-auto rounded-xl ring-1 ring-slate-200">
        <table className="w-full border-collapse text-sm">
          <thead>
            <tr className="bg-slate-50 text-xs font-medium text-slate-600">
              <th rowSpan={2} className="px-3 py-2 text-left">
                Disciplina
              </th>
              {periods.map((p) => (
                <th key={p} colSpan={3} className="border-l border-slate-200 px-2 pt-2 pb-1">
                  {p.replace("Bim", "bimestre")}
                </th>
              ))}
              <th rowSpan={2} className="border-l border-slate-200 px-2 py-2" title="Soma dos bimestres">
                Soma
              </th>
              <th rowSpan={2} className="px-2 py-2" title="Soma dos bimestres ÷ 4">
                5º conceito
              </th>
            </tr>
            <tr className="bg-slate-50 text-[11px] text-slate-500">
              {periods.map((p) => (
                <Sub key={p} />
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {lines.map(({ subject, cell }) => (
              <SubjectLine key={subject.id} name={subject.name} cell={cell} passing={passing} />
            ))}
          </tbody>
          <tfoot className="border-t-2 border-slate-200 bg-slate-50 text-xs text-slate-600">
            <tr>
              <td className="px-3 py-1.5 font-medium">Faltas no bimestre</td>
              {totals.map((t, p) => (
                <td key={p} colSpan={3} className="border-l border-slate-200 text-center tabular-nums">
                  {t.absences == null ? "–" : `${t.absences}${t.compensated ? ` (${t.compensated} comp.)` : ""}`}
                </td>
              ))}
              <td colSpan={2} className="border-l border-slate-200" />
            </tr>
            <tr>
              <td className="px-3 py-1.5 font-medium">Frequência no bimestre</td>
              {totals.map((t, p) => (
                <td
                  key={p}
                  colSpan={3}
                  className={`border-l border-slate-200 text-center tabular-nums ${
                    t.attendance != null && t.attendance < rules.minAttendance ? "font-semibold text-rose-600" : ""
                  }`}
                >
                  {formatPercent(t.attendance)}
                </td>
              ))}
              <td colSpan={2} className="border-l border-slate-200" />
            </tr>
          </tfoot>
        </table>
      </div>

      {row.notes && <p className="mt-4 text-sm text-amber-700">{row.notes}</p>}
      <p className="mt-3 text-xs text-slate-500">
        M: nota · F: faltas · AC: ausências compensadas. Vermelho: abaixo de {formatScore(passing)}; azul:{" "}
        {formatScore(passing)} ou mais. 5º conceito = soma dos 4 bimestres ÷ 4.
        {anyPartial && " * Faltam notas: média só dos bimestres lançados."}
      </p>
    </div>
  );
}

function Sub() {
  return (
    <>
      <th className="border-l border-slate-200 px-1 pb-1.5 font-medium">M</th>
      <th className="px-1 pb-1.5 font-medium">F</th>
      <th className="px-1 pb-1.5 font-medium">AC</th>
    </>
  );
}

function SubjectLine({ name, cell, passing }: { name: string; cell: SubjectCell; passing: number }) {
  const o = cell.outcome!;
  const sum = cell.scores.reduce<number>((acc, v) => acc + (v ?? 0), 0);
  const anyScore = cell.scores.some((v) => v != null);
  return (
    <tr>
      <td className="px-3 py-1.5 text-slate-700">{name}</td>
      {cell.scores.map((score, p) => (
        <PeriodCells
          key={p}
          score={score}
          absences={cell.absences[p] ?? null}
          compensated={cell.compensated[p] ?? null}
          passing={passing}
        />
      ))}
      <td
        className={`border-l border-slate-200 px-2 text-center tabular-nums ${o.complete ? "text-slate-800" : "text-slate-400 italic"}`}
      >
        {anyScore ? formatScore(sum) : "–"}
      </td>
      <td className="px-2 py-1 text-center">
        {o.average == null ? (
          <span className="text-slate-300">–</span>
        ) : (
          <span
            className={`inline-block min-w-11 rounded-md px-1.5 py-0.5 text-base tabular-nums ${gradeTone(o.average, passing)} ${
              o.complete ? "font-semibold" : "italic"
            }`}
          >
            {formatScore(o.average)}
            {!o.complete && "*"}
          </span>
        )}
      </td>
    </tr>
  );
}

function PeriodCells({
  score,
  absences,
  compensated,
  passing,
}: {
  score: number | null;
  absences: number | null;
  compensated: number | null;
  passing: number;
}) {
  return (
    <>
      <td className="border-l border-slate-200 px-1 py-1 text-center">
        <span className={`inline-block min-w-7 rounded px-1 tabular-nums ${gradeTone(score, passing)}`}>
          {score == null ? "–" : formatScore(score)}
        </span>
      </td>
      <td className="px-1 text-center text-slate-500 tabular-nums">{absences ?? "–"}</td>
      <td className="px-1 text-center text-slate-400 tabular-nums">{compensated ?? "–"}</td>
    </>
  );
}

/** Faltas e frequência de um bimestre somando todas as disciplinas. */
function periodTotals(cells: SubjectCell[], p: number) {
  let absences: number | null = null;
  let compensated = 0;
  let classes = 0;
  let effective = 0;
  for (const c of cells) {
    const a = c.absences[p];
    if (a == null) continue;
    const comp = c.compensated[p] ?? 0;
    absences = (absences ?? 0) + a;
    compensated += comp;
    const k = c.classes[p];
    if (k != null) {
      classes += k;
      effective += Math.max(a - comp, 0);
    }
  }
  return { absences, compensated, attendance: classes > 0 ? 1 - effective / classes : null };
}

const DECISIONS: { value: CouncilDecision; label: string; on: string }[] = [
  { value: "promoted", label: "Promovido", on: "bg-blue-600 text-white ring-blue-600" },
  { value: "retained", label: "Retido", on: "bg-rose-600 text-white ring-rose-600" },
];

function DecisionPicker({
  value,
  onChange,
}: {
  value: CouncilDecision | null;
  onChange: (d: CouncilDecision | null) => void;
}) {
  return (
    <div className="flex gap-2">
      {DECISIONS.map((d) => (
        <button
          key={d.value}
          title={value === d.value ? "Clique de novo para desmarcar" : undefined}
          onClick={(e) => {
            // Sem foco preso no botão: ao passar para o próximo aluno ele não parece marcado.
            e.currentTarget.blur();
            onChange(value === d.value ? null : d.value);
          }}
          className={`flex-1 rounded-lg px-3 py-1.5 text-sm font-semibold ring-1 transition ${
            value === d.value ? d.on : "bg-white text-slate-600 ring-slate-300 hover:bg-slate-100"
          }`}
        >
          {d.label}
        </button>
      ))}
    </div>
  );
}

function InactiveStatus({ status }: { status: string }) {
  return (
    <span className="text-sm font-medium text-amber-700">
      {status} — fora do conselho
    </span>
  );
}

export function DecisionText({ value }: { value: CouncilDecision | null }) {
  const d = DECISIONS.find((x) => x.value === value);
  if (!d) return <span className="text-slate-400">Não decidido</span>;
  return (
    <span className={`text-lg font-semibold ${value === "retained" ? "text-rose-600" : "text-blue-700"}`}>
      {d.label}
    </span>
  );
}

function Box({ label, value, alert, hint }: { label: string; value: string; alert?: boolean; hint?: string }) {
  return (
    <div className={`rounded-xl px-4 py-3 ring-1 ${alert ? "bg-rose-50 ring-rose-200" : "bg-slate-50 ring-slate-200"}`}>
      <div className="text-xs font-medium text-slate-500">{label}</div>
      <div className={`mt-1 text-2xl font-semibold tabular-nums ${alert ? "text-rose-600" : "text-slate-900"}`}>
        {value}
      </div>
      {hint && <div className="text-xs text-slate-500">{hint}</div>}
    </div>
  );
}

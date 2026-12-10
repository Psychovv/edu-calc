import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, ChevronDown, Trash2 } from "lucide-react";
import type { ClassPanel } from "../bindings/ClassPanel";
import type { ClassPanelRow } from "../bindings/ClassPanelRow";
import type { GradingRules } from "../bindings/GradingRules";
import type { SubjectCell } from "../bindings/SubjectCell";
import { api } from "../lib/api";
import { abbreviate, formatPercent, formatScore } from "../lib/format";
import { ConfirmButton } from "./ConfirmButton";
import { Select, buttonClass } from "./Modal";
import { StudentReport } from "./StudentReport";

type Props = {
  classId: number;
  rules: GradingRules;
  run: <T>(action: () => Promise<T>) => Promise<T>;
  onOpenSubject: (id: number) => void;
  onDeleteClass: (id: number) => void;
};

type Sort = "name" | "failing" | "attendance";

export function ClassView({ classId, rules, run, onOpenSubject, onDeleteClass }: Props) {
  const [panel, setPanel] = useState<ClassPanel | null>(null);
  const [showInactive, setShowInactive] = useState(false);
  const [sort, setSort] = useState<Sort>("name");
  const [selected, setSelected] = useState<ClassPanelRow | null>(null);

  const reload = useCallback(
    () => run(() => api.getClassPanel(classId)).then(setPanel),
    [run, classId],
  );

  useEffect(() => {
    setPanel(null);
    reload().catch(() => {});
  }, [reload, rules]);

  const rows = useMemo(() => {
    if (!panel) return [];
    const list = panel.rows.filter((r) => showInactive || r.active);
    const byName = (a: ClassPanelRow, b: ClassPanelRow) =>
      a.student.name.localeCompare(b.student.name, "pt-BR");
    const sorters: Record<Sort, (a: ClassPanelRow, b: ClassPanelRow) => number> = {
      name: byName,
      failing: (a, b) =>
        b.summary.failing - a.summary.failing || b.summary.atRisk - a.summary.atRisk || byName(a, b),
      attendance: (a, b) => (a.summary.attendance ?? 2) - (b.summary.attendance ?? 2) || byName(a, b),
    };
    return [...list].sort((a, b) => Number(b.active) - Number(a.active) || sorters[sort](a, b));
  }, [panel, showInactive, sort]);

  if (!panel) return <div className="p-10 text-slate-400">Carregando…</div>;

  const active = panel.rows.filter((r) => r.active);
  const inactiveCount = panel.rows.length - active.length;
  const withFailing = active.filter((r) => r.summary.failing > 0).length;
  const atRisk = active.filter((r) => r.summary.failing === 0 && r.summary.atRisk > 0).length;
  const lowAttendance = active.filter((r) => r.summary.lowAttendance).length;
  const minAttendance = formatPercent(rules.minAttendance);

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-start justify-between gap-4 border-b border-slate-200 bg-white px-8 py-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-slate-900">{panel.class.name}</h1>
          <p className="mt-1 text-sm text-slate-500">
            {[panel.class.school, panel.class.year].filter(Boolean).join(" · ")}
            {" · "}
            {active.length} alunos ativos · {panel.subjects.length} disciplinas
          </p>
        </div>
        <ConfirmButton
          className={buttonClass.ghost}
          confirmLabel="Excluir turma?"
          onConfirm={() => onDeleteClass(panel.class.id)}
        >
          <Trash2 size={15} /> Excluir
        </ConfirmButton>
      </header>

      <div className="flex-1 overflow-auto px-8 py-6">
        <div className="mb-6 grid grid-cols-2 gap-3 md:grid-cols-4">
          <Stat label="Alunos ativos" value={active.length} />
          <Stat label="Com matéria no vermelho" value={withFailing} tone="rose" />
          <Stat
            label="Em risco (média parcial abaixo de 5)"
            value={atRisk}
            tone="amber"
            hint="Ainda sem todas as notas, mas com média parcial abaixo da média."
          />
          <Stat label={`Frequência abaixo de ${minAttendance}`} value={lowAttendance} tone="rose" />
        </div>

        {panel.warnings.length > 0 && (
          <details className="group mb-6 rounded-xl bg-amber-50 ring-1 ring-amber-200" open={panel.warnings.length <= 5}>
            <summary className="flex cursor-pointer list-none items-center gap-2 px-4 py-3 text-sm font-medium text-amber-800">
              <AlertTriangle size={16} />
              Conferir antes do relatório final ({panel.warnings.length})
              <ChevronDown size={16} className="ml-auto transition group-open:rotate-180" />
            </summary>
            <ul className="max-h-72 space-y-1.5 overflow-auto border-t border-amber-200 px-4 py-3 text-sm text-amber-900">
              {panel.warnings.map((w, i) => (
                <li key={i}>
                  {w.student && <strong className="font-semibold">{w.student}: </strong>}
                  {w.message}
                </li>
              ))}
            </ul>
          </details>
        )}

        <div className="mb-3 flex items-center justify-between gap-4">
          <div className="flex items-center gap-2 text-sm text-slate-600">
            Ordenar por
            <div className="w-56">
              <Select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
                <option value="name">Nome</option>
                <option value="failing">Matérias no vermelho</option>
                <option value="attendance">Menor frequência</option>
              </Select>
            </div>
          </div>
          {inactiveCount > 0 && (
            <label className="flex items-center gap-2 text-sm text-slate-600">
              <input
                type="checkbox"
                className="h-4 w-4 accent-brand-600"
                checked={showInactive}
                onChange={(e) => setShowInactive(e.target.checked)}
              />
              Mostrar {inactiveCount} não ativos
            </label>
          )}
        </div>

        <div className="overflow-x-auto rounded-xl bg-white shadow-sm ring-1 ring-slate-200">
          <table className="w-full border-collapse text-sm">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50/80 text-xs font-medium text-slate-500">
                <th className="sticky left-0 z-10 min-w-52 bg-slate-50 px-4 py-2.5 text-left">Aluno</th>
                {panel.subjects.map((s) => (
                  <th key={s.id} className="px-1 py-2.5">
                    <button
                      title={`${s.name} — abrir diário da disciplina`}
                      onClick={() => onOpenSubject(s.id)}
                      className="rounded px-1.5 py-0.5 whitespace-nowrap hover:bg-slate-200/70 hover:text-slate-800"
                    >
                      {abbreviate(s.name)}
                    </button>
                  </th>
                ))}
                <th className="px-2 py-2.5">Vermelho</th>
                <th className="px-2 py-2.5">Freq.</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {rows.map((r) => (
                <tr
                  key={r.student.id}
                  onClick={() => setSelected(r)}
                  className={`group cursor-pointer transition hover:bg-brand-50/40 ${r.active ? "" : "text-slate-400"}`}
                >
                  <td className="sticky left-0 z-10 bg-white px-4 py-2 group-hover:bg-brand-50">
                    <div className="font-medium">{r.student.name}</div>
                    {!r.active && (
                      <div className="text-xs font-medium text-amber-700">{r.status}</div>
                    )}
                  </td>
                  {r.cells.map((c, i) => (
                    <td key={i} className="px-1 py-1 text-center">
                      <Cell cell={c} passing={rules.passingAverage} />
                    </td>
                  ))}
                  <td className="px-2 text-center">
                    <FailingBadge failing={r.summary.failing} atRisk={r.summary.atRisk} />
                  </td>
                  <td
                    className={`px-2 text-center tabular-nums whitespace-nowrap ${r.summary.lowAttendance ? "font-semibold text-rose-600" : "text-slate-600"}`}
                    title={
                      r.attendanceSource === "estimated"
                        ? "Estimada a partir do boletim"
                        : r.attendanceSource === "exact"
                          ? "Frequência anual oficial (mapão)"
                          : undefined
                    }
                  >
                    {r.attendanceSource === "estimated" && "≈ "}
                    {formatPercent(r.summary.attendance)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="mt-3 text-xs text-slate-500">
          Média de cada disciplina = soma dos bimestres ÷ 4. Em cinza: média parcial (faltam notas).
          Clique num aluno para ver o boletim completo.
        </p>
      </div>

      {selected && (
        <StudentReport
          row={selected}
          panel={panel}
          rules={rules}
          onClose={() => setSelected(null)}
        />
      )}
    </div>
  );
}

function Cell({ cell, passing }: { cell: SubjectCell; passing: number }) {
  const o = cell.outcome;
  if (!o) return <span className="text-slate-300">·</span>;
  if (o.average == null) return <span className="text-slate-300">–</span>;
  const below = o.average < passing;
  const style = o.complete
    ? below
      ? "bg-rose-50 font-semibold text-rose-700 ring-1 ring-rose-200"
      : "text-slate-800"
    : below
      ? "text-amber-600 italic"
      : "text-slate-400 italic";
  return (
    <span
      className={`inline-block min-w-10 rounded-md px-1.5 py-0.5 tabular-nums ${style}`}
      title={cell.scores.map((s, i) => `${i + 1}º: ${s ?? "–"}`).join("   ")}
    >
      {formatScore(o.average)}
    </span>
  );
}

function FailingBadge({ failing, atRisk }: { failing: number; atRisk: number }) {
  if (failing > 0)
    return (
      <span className="inline-flex min-w-7 justify-center rounded-full bg-rose-600 px-2 py-0.5 text-xs font-semibold text-white">
        {failing}
      </span>
    );
  if (atRisk > 0)
    return (
      <span
        className="inline-flex min-w-7 justify-center rounded-full bg-amber-100 px-2 py-0.5 text-xs font-semibold text-amber-800"
        title="Em risco: média parcial abaixo da média"
      >
        {atRisk}?
      </span>
    );
  return <span className="text-slate-300">0</span>;
}

function Stat({
  label,
  value,
  tone,
  hint,
}: {
  label: string;
  value: number;
  tone?: "amber" | "rose";
  hint?: string;
}) {
  const color = tone === "amber" ? "text-amber-600" : tone === "rose" ? "text-rose-600" : "text-slate-900";
  return (
    <div className="rounded-xl bg-white px-4 py-3 shadow-sm ring-1 ring-slate-200" title={hint}>
      <div className="text-xs font-medium text-slate-500">{label}</div>
      <div className={`mt-1 text-2xl font-semibold tabular-nums ${value > 0 ? color : "text-slate-900"}`}>
        {value}
      </div>
    </div>
  );
}

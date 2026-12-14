import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, ChevronDown, FileStack, Printer, Search, Trash2 } from "lucide-react";
import type { ClassPanel } from "../bindings/ClassPanel";
import type { ClassPanelRow } from "../bindings/ClassPanelRow";
import type { CouncilDecision } from "../bindings/CouncilDecision";
import type { GradingRules } from "../bindings/GradingRules";
import type { SubjectCell } from "../bindings/SubjectCell";
import { api } from "../lib/api";
import { abbreviate, formatPercent, formatScore, gradeTone } from "../lib/format";
import { ConfirmButton } from "./ConfirmButton";
import { Select, buttonClass, inputClass } from "./Modal";
import { PrintOnly } from "./PrintOnly";
import { PrintableReport, StudentReport } from "./StudentReport";

type Props = {
  classId: number;
  rules: GradingRules;
  run: <T>(action: () => Promise<T>) => Promise<T>;
  onOpenSubject: (id: number) => void;
  onDeleteClass: (id: number) => void;
};

type Sort = "number" | "name" | "failing" | "attendance";

export function ClassView({ classId, rules, run, onOpenSubject, onDeleteClass }: Props) {
  const [panel, setPanel] = useState<ClassPanel | null>(null);
  const [showInactive, setShowInactive] = useState(true);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("number");
  const [selectedId, setSelectedId] = useState<number | null>(null);
  /** O que "Imprimir" manda para a impressora quando nenhum boletim está aberto. */
  const [printMode, setPrintMode] = useState<"class" | "reports">("class");

  // Os boletins só entram na página depois do render; aí abre a impressão.
  useEffect(() => {
    if (printMode !== "reports") return;
    const done = () => setPrintMode("class");
    window.addEventListener("afterprint", done, { once: true });
    const id = requestAnimationFrame(() => window.print());
    return () => {
      cancelAnimationFrame(id);
      window.removeEventListener("afterprint", done);
    };
  }, [printMode]);

  const reload = useCallback(
    () => run(() => api.getClassPanel(classId)).then(setPanel),
    [run, classId],
  );

  useEffect(() => {
    setPanel(null);
    setSelectedId(null);
    reload().catch(() => {});
  }, [reload, rules]);

  const rows = useMemo(() => {
    if (!panel) return [];
    const q = normalize(query.trim());
    const list = panel.rows.filter(
      (r) =>
        (showInactive || r.active) &&
        (!q || normalize(r.student.name).includes(q) || (/^\d+$/.test(q) && String(r.number) === q)),
    );
    const byName = (a: ClassPanelRow, b: ClassPanelRow) =>
      a.student.name.localeCompare(b.student.name, "pt-BR");
    const sorters: Record<Sort, (a: ClassPanelRow, b: ClassPanelRow) => number> = {
      number: (a, b) => (a.number ?? Infinity) - (b.number ?? Infinity) || byName(a, b),
      name: byName,
      failing: (a, b) =>
        b.summary.failing - a.summary.failing || b.summary.atRisk - a.summary.atRisk || byName(a, b),
      attendance: (a, b) => (a.summary.attendance ?? 2) - (b.summary.attendance ?? 2) || byName(a, b),
    };
    // Pelo nº de chamada, todos na ordem do mapão; nos outros, ativos primeiro.
    if (sort === "number") return [...list].sort(sorters.number);
    return [...list].sort((a, b) => Number(b.active) - Number(a.active) || sorters[sort](a, b));
  }, [panel, showInactive, sort, query]);

  const navigate = useCallback((i: number) => setSelectedId(rows[i]?.student.id ?? null), [rows]);
  const decide = useCallback(
    (row: ClassPanelRow, decision: CouncilDecision | null) =>
      run(() => api.setDecision(classId, row.student.id, decision))
        .then(reload)
        .catch(() => {}),
    [run, classId, reload],
  );

  if (!panel) return <div className="p-10 text-slate-400">Carregando…</div>;

  const active = panel.rows.filter((r) => r.active);
  const inactiveCount = panel.rows.length - active.length;
  const withFailing = active.filter((r) => r.summary.failing > 0).length;
  const atRisk = active.filter((r) => r.summary.failing === 0 && r.summary.atRisk > 0).length;
  const lowAttendance = active.filter((r) => r.summary.lowAttendance).length;
  const promoted = active.filter((r) => r.decision === "promoted").length;
  const retained = active.filter((r) => r.decision === "retained").length;
  const minAttendance = formatPercent(rules.minAttendance);
  const selectedIndex = rows.findIndex((r) => r.student.id === selectedId);
  const inactiveByStatus = Object.entries(
    panel.rows
      .filter((r) => !r.active)
      .reduce<Record<string, number>>((acc, r) => ({ ...acc, [r.status]: (acc[r.status] ?? 0) + 1 }), {}),
  ).sort((a, b) => b[1] - a[1]);
  const studentWarnings = new Map<string, string[]>();
  for (const w of panel.warnings) {
    if (w.student) studentWarnings.set(w.student, [...(studentWarnings.get(w.student) ?? []), w.message]);
  }
  const legend =
    "Nota de cada disciplina = 5º conceito (soma dos 4 bimestres ÷ 4). Vermelho: abaixo de 5; azul: 5 ou mais. " +
    "Em itálico: faltam notas (média só dos bimestres lançados).";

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
        <div className="flex items-center gap-2">
          <button className={buttonClass.secondary} onClick={() => window.print()}>
            <Printer size={15} /> Imprimir turma
          </button>
          <button
            className={buttonClass.secondary}
            title="Um boletim por página, na ordem da tabela"
            onClick={() => setPrintMode("reports")}
          >
            <FileStack size={15} /> Imprimir boletins
          </button>
          <ConfirmButton
            className={buttonClass.ghost}
            confirmLabel="Excluir turma?"
            onConfirm={() => onDeleteClass(panel.class.id)}
          >
            <Trash2 size={15} /> Excluir
          </ConfirmButton>
        </div>
      </header>

      <div className="flex-1 overflow-auto px-8 py-6">
        <div className="mb-6 grid grid-cols-2 gap-3 md:grid-cols-5">
          <Stat label="Alunos ativos" value={active.length} />
          <Stat label="Com matéria no vermelho" value={withFailing} tone="rose" />
          <Stat
            label="Em risco (média parcial abaixo de 5)"
            value={atRisk}
            tone="amber"
            hint="Ainda sem todas as notas, mas com média parcial abaixo da média."
          />
          <Stat label={`Frequência abaixo de ${minAttendance}`} value={lowAttendance} tone="rose" />
          <Stat
            label="Decididos no conselho"
            value={`${promoted + retained} de ${active.length}`}
            detail={promoted + retained > 0 ? `${promoted} promovido(s) · ${retained} retido(s)` : "Nenhuma decisão ainda"}
          />
        </div>

        {(inactiveCount > 0 || panel.warnings.length > 0) && (
          <div className="mb-6 rounded-xl bg-amber-50 ring-1 ring-amber-200">
            <div className="flex flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3">
              <div className="flex items-center gap-2 text-sm font-semibold text-amber-800">
                <AlertTriangle size={16} />
                Conferir antes do relatório final
              </div>
              {inactiveCount > 0 && (
                <label className="flex cursor-pointer items-center gap-2 text-sm text-amber-900">
                  <input
                    type="checkbox"
                    className="h-4 w-4 accent-amber-600"
                    checked={showInactive}
                    onChange={(e) => setShowInactive(e.target.checked)}
                  />
                  Mostrar na lista os {inactiveCount} transferidos / remanejados
                </label>
              )}
            </div>
            {inactiveCount > 0 && (
              <p className="border-t border-amber-200 px-4 py-2.5 text-sm text-amber-900">
                {inactiveByStatus.map(([status, n]) => `${n} ${status}`).join(" · ")}. Aparecem em cinza, com a
                situação embaixo do nome, e ficam fora dos totais e do conselho.
              </p>
            )}
            {panel.warnings.length > 0 && (
              <details className="group border-t border-amber-200" open={panel.warnings.length <= 5}>
                <summary className="flex cursor-pointer list-none items-center gap-2 px-4 py-2.5 text-sm font-medium text-amber-800">
                  Outros avisos ({panel.warnings.length})
                  <ChevronDown size={16} className="transition group-open:rotate-180" />
                </summary>
                <ul className="max-h-60 space-y-1.5 overflow-auto px-4 pb-3 text-sm text-amber-900">
                  {panel.warnings.map((w, i) => (
                    <li key={i}>
                      {w.student && <strong className="font-semibold">{w.student}: </strong>}
                      {w.message}
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </div>
        )}

        <div className="mb-3 flex flex-wrap items-center justify-between gap-4">
          <div className="relative w-72">
            <Search size={16} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.key === "Escape" && setQuery("")}
              placeholder="Buscar aluno pelo nome ou nº…"
              className={`${inputClass} pl-9`}
            />
          </div>
          <div className="flex items-center gap-2 text-sm text-slate-600">
            Ordenar por
            <div className="w-56">
              <Select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
                <option value="number">Nº de chamada</option>
                <option value="name">Nome</option>
                <option value="failing">Matérias no vermelho</option>
                <option value="attendance">Menor frequência</option>
              </Select>
            </div>
          </div>
        </div>

        <div className="overflow-x-auto rounded-xl bg-white shadow-sm ring-1 ring-slate-200">
          <ClassTable
            panel={panel}
            rows={rows}
            passing={rules.passingAverage}
            onSelect={(r) => setSelectedId(r.student.id)}
            onOpenSubject={onOpenSubject}
            warnings={studentWarnings}
          />
          {rows.length === 0 && (
            <p className="px-4 py-8 text-center text-sm text-slate-500">Nenhum aluno encontrado para "{query}".</p>
          )}
        </div>
        <p className="mt-3 text-xs text-slate-500">{legend} Clique num aluno para abrir o boletim.</p>

        <h2 className="mt-8 mb-3 text-base font-semibold text-slate-900">Desempenho por disciplina</h2>
        <div className="overflow-x-auto rounded-xl bg-white shadow-sm ring-1 ring-slate-200">
          <SubjectStats panel={panel} rows={active} passing={rules.passingAverage} />
        </div>
        <p className="mt-3 text-xs text-slate-500">
          Só alunos ativos. Média = média do 5º conceito dos alunos com as 4 notas; "no vermelho" = 5º conceito abaixo
          de 5.
        </p>
      </div>

      {selectedIndex >= 0 ? (
        <StudentReport
          rows={rows}
          index={selectedIndex}
          panel={panel}
          rules={rules}
          onNavigate={navigate}
          onDecision={decide}
          onClose={() => setSelectedId(null)}
        />
      ) : printMode === "reports" ? (
        <PrintOnly>
          {rows
            .filter((r) => r.active)
            .map((r) => (
              <PrintableReport key={r.student.id} row={r} panel={panel} rules={rules} />
            ))}
        </PrintOnly>
      ) : (
        <PrintOnly>
          <h1 className="text-lg font-semibold">{panel.class.name} — conselho de classe</h1>
          <p className="mb-3 text-slate-600">
            {[panel.class.school, panel.class.year].filter(Boolean).join(" · ")} · {active.length} alunos ativos ·{" "}
            {withFailing} com matéria no vermelho · {promoted} promovido(s), {retained} retido(s)
          </p>
          <ClassTable panel={panel} rows={rows} passing={rules.passingAverage} forPrint />
          <p className="mt-2 text-slate-500">{legend}</p>
          <h2 className="mt-4 mb-2 font-semibold" style={{ breakBefore: "page" }}>
            Desempenho por disciplina (alunos ativos)
          </h2>
          <SubjectStats panel={panel} rows={active} passing={rules.passingAverage} />
        </PrintOnly>
      )}
    </div>
  );
}

function ClassTable({
  panel,
  rows,
  passing,
  onSelect,
  onOpenSubject,
  forPrint,
  warnings,
}: {
  panel: ClassPanel;
  rows: ClassPanelRow[];
  passing: number;
  onSelect?: (r: ClassPanelRow) => void;
  onOpenSubject?: (id: number) => void;
  /** Impressão: sem coluna fixa nem botões. */
  forPrint?: boolean;
  /** Avisos por aluno (nome → mensagens), mostrados como ⚠ ao lado do nome. */
  warnings?: Map<string, string[]>;
}) {
  const sticky = forPrint ? "" : "sticky left-0 z-10";
  return (
    <table className="w-full border-collapse text-sm">
      <thead>
        <tr className="border-b border-slate-200 bg-slate-50/80 text-xs font-medium text-slate-500">
          <th className={`${sticky} min-w-56 bg-slate-50 px-4 py-2.5 text-left`}>Aluno</th>
          {panel.subjects.map((s) => (
            <th key={s.id} className="px-1 py-2.5" title={s.name}>
              {onOpenSubject ? (
                <button
                  title={`${s.name} — abrir diário da disciplina`}
                  onClick={() => onOpenSubject(s.id)}
                  className="rounded px-1.5 py-0.5 whitespace-nowrap hover:bg-slate-200/70 hover:text-slate-800"
                >
                  {abbreviate(s.name)}
                </button>
              ) : (
                abbreviate(s.name)
              )}
            </th>
          ))}
          <th className="px-2 py-2.5">Vermelho</th>
          <th className="px-2 py-2.5">Freq.</th>
          <th className="px-2 py-2.5">Conselho</th>
        </tr>
      </thead>
      <tbody className="divide-y divide-slate-100">
        {rows.map((r) => (
          <tr
            key={r.student.id}
            onClick={onSelect && (() => onSelect(r))}
            className={`group transition ${onSelect ? "cursor-pointer hover:bg-brand-50/40" : ""} ${r.active ? "" : "text-slate-400"}`}
          >
            <td className={`${sticky} bg-white px-4 py-1.5 ${onSelect ? "group-hover:bg-brand-50" : ""}`}>
              <div className="font-medium">
                {r.number != null && <span className="mr-1.5 text-xs text-slate-400 tabular-nums">{r.number}</span>}
                {r.student.name}
                {warnings?.has(r.student.name) && (
                  <span title={warnings.get(r.student.name)!.join("\n")} className="ml-1.5 inline-block align-[-2px] text-amber-500">
                    <AlertTriangle size={14} />
                  </span>
                )}
              </div>
              {!r.active && (
                <span className="mt-0.5 inline-block rounded bg-amber-100 px-1.5 text-xs font-medium text-amber-800">
                  {r.status}
                </span>
              )}
            </td>
            {r.cells.map((c, i) => (
              <td key={i} className="px-1 py-1 text-center">
                <Cell cell={c} passing={passing} />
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
            <td className="px-2 text-center">
              <DecisionBadge decision={r.decision} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** Por disciplina: média do 5º conceito, quantos no vermelho e quantos com nota faltando. */
function SubjectStats({ panel, rows, passing }: { panel: ClassPanel; rows: ClassPanelRow[]; passing: number }) {
  const stats = panel.subjects.map((subject, i) => {
    const outcomes = rows.map((r) => r.cells[i]!.outcome).filter((o) => o != null);
    const complete = outcomes.filter((o) => o.complete && o.average != null);
    const red = complete.filter((o) => o.average! < passing).length;
    const mean = complete.length ? complete.reduce((acc, o) => acc + o.average!, 0) / complete.length : null;
    return { subject, students: outcomes.length, mean, red, missing: outcomes.length - complete.length };
  });
  return (
    <table className="w-full border-collapse text-sm">
      <thead>
        <tr className="border-b border-slate-200 bg-slate-50/80 text-xs font-medium text-slate-500">
          <th className="px-4 py-2.5 text-left">Disciplina</th>
          <th className="px-3 py-2.5">Alunos</th>
          <th className="px-3 py-2.5">Média da turma</th>
          <th className="px-3 py-2.5">No vermelho</th>
          <th className="px-3 py-2.5">Com nota faltando</th>
          <th className="w-1/4 px-4 py-2.5 text-left">Distribuição</th>
        </tr>
      </thead>
      <tbody className="divide-y divide-slate-100">
        {stats.map(({ subject, students, mean, red, missing }) => {
          const blue = students - red - missing;
          const pct = (n: number) => `${students ? (n / students) * 100 : 0}%`;
          return (
            <tr key={subject.id}>
              <td className="px-4 py-1.5 text-slate-700">{subject.name}</td>
              <td className="px-3 text-center text-slate-500 tabular-nums">{students}</td>
              <td className="px-3 text-center">
                {mean == null ? (
                  <span className="text-slate-300">–</span>
                ) : (
                  <span className={`inline-block min-w-10 rounded-md px-1.5 py-0.5 tabular-nums ${gradeTone(mean, passing)}`}>
                    {formatScore(Math.round(mean * 10) / 10)}
                  </span>
                )}
              </td>
              <td className={`px-3 text-center tabular-nums ${red ? "font-semibold text-rose-600" : "text-slate-300"}`}>
                {red}
                {red > 0 && <span className="ml-1 text-xs font-normal text-slate-400">({Math.round((red / students) * 100)}%)</span>}
              </td>
              <td className={`px-3 text-center tabular-nums ${missing ? "text-amber-600" : "text-slate-300"}`}>{missing}</td>
              <td className="px-4">
                <div className="flex h-2.5 overflow-hidden rounded-full bg-slate-100" title={`${blue} azul · ${red} vermelho · ${missing} com nota faltando`}>
                  <div className="bg-blue-500" style={{ width: pct(blue) }} />
                  <div className="bg-rose-500" style={{ width: pct(red) }} />
                  <div className="bg-amber-300" style={{ width: pct(missing) }} />
                </div>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

function Cell({ cell, passing }: { cell: SubjectCell; passing: number }) {
  const o = cell.outcome;
  if (!o) return <span className="text-slate-300">·</span>;
  if (o.average == null) return <span className="text-slate-300">–</span>;
  return (
    <span
      className={`inline-block min-w-10 rounded-md px-1.5 py-0.5 tabular-nums ${gradeTone(o.average, passing)} ${o.complete ? "" : "italic opacity-75"}`}
      title={cell.scores.map((s, i) => `${i + 1}º: ${s ?? "–"}`).join("   ")}
    >
      {formatScore(o.average)}
    </span>
  );
}

function DecisionBadge({ decision }: { decision: CouncilDecision | null }) {
  if (decision === "promoted")
    return (
      <span className="inline-flex rounded-full bg-blue-50 px-2 py-0.5 text-xs font-semibold text-blue-700 ring-1 ring-blue-200">
        Promovido
      </span>
    );
  if (decision === "retained")
    return (
      <span className="inline-flex rounded-full bg-rose-50 px-2 py-0.5 text-xs font-semibold text-rose-700 ring-1 ring-rose-200">
        Retido
      </span>
    );
  return <span className="text-slate-300">–</span>;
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
  detail,
}: {
  label: string;
  value: number | string;
  tone?: "amber" | "rose";
  hint?: string;
  detail?: string;
}) {
  const color = tone === "amber" ? "text-amber-600" : tone === "rose" ? "text-rose-600" : "text-slate-900";
  const highlighted = typeof value === "number" && value > 0;
  return (
    <div className="rounded-xl bg-white px-4 py-3 shadow-sm ring-1 ring-slate-200" title={hint}>
      <div className="text-xs font-medium text-slate-500">{label}</div>
      <div className={`mt-1 text-2xl font-semibold tabular-nums ${highlighted ? color : "text-slate-900"}`}>
        {value}
      </div>
      {detail && <div className="text-xs text-slate-500">{detail}</div>}
    </div>
  );
}

/** Para buscar sem ligar para acentos nem maiúsculas. */
function normalize(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

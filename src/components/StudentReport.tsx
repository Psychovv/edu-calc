import type { ClassPanel } from "../bindings/ClassPanel";
import type { ClassPanelRow } from "../bindings/ClassPanelRow";
import type { GradingRules } from "../bindings/GradingRules";
import { formatPercent, formatScore } from "../lib/format";
import { Modal } from "./Modal";
import { StatusBadge } from "./StatusBadge";

/** Boletim de um aluno: todas as disciplinas, bimestre a bimestre. */
export function StudentReport({
  row,
  panel,
  rules,
  onClose,
}: {
  row: ClassPanelRow;
  panel: ClassPanel;
  rules: GradingRules;
  onClose: () => void;
}) {
  const s = row.summary;
  return (
    <Modal
      wide
      onClose={onClose}
      title={
        <div>
          <div>{row.student.name}</div>
          <div className="mt-1 text-sm font-normal text-slate-500">
            {panel.class.name}
            {row.student.ra && ` · RA ${row.student.ra}`}
            {row.status && ` · ${row.status}`}
          </div>
        </div>
      }
    >
      <div className="mb-5 grid grid-cols-3 gap-3">
        <Box label="Matérias no vermelho" value={String(s.failing)} alert={s.failing > 0} />
        <Box
          label={row.attendanceSource === "estimated" ? "Frequência total (estimada)" : "Frequência total"}
          value={formatPercent(s.attendance)}
          alert={s.lowAttendance}
          hint={`Mínimo: ${formatPercent(rules.minAttendance)}`}
        />
        <Box label="Disciplinas com notas pendentes" value={String(s.pending)} />
      </div>

      <div className="overflow-x-auto rounded-xl ring-1 ring-slate-200">
        <table className="w-full text-sm">
          <thead>
            <tr className="bg-slate-50 text-xs font-medium text-slate-500">
              <th className="px-4 py-2 text-left">Disciplina</th>
              {panel.periods.map((p) => (
                <th key={p} className="px-2 py-2">
                  {p}
                </th>
              ))}
              <th className="px-2 py-2">Média</th>
              <th className="px-4 py-2 text-left">Situação</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {panel.subjects.map((subject, i) => {
              const cell = row.cells[i]!;
              const o = cell.outcome;
              return (
                <tr key={subject.id}>
                  <td className="px-4 py-2 text-slate-700">{subject.name}</td>
                  {panel.periods.map((_, p) => (
                    <td key={p} className="px-2 py-2 text-center tabular-nums">
                      <div className={cell.scores[p] == null ? "text-slate-300" : "font-medium text-slate-800"}>
                        {cell.scores[p] == null ? "–" : formatScore(cell.scores[p])}
                      </div>
                      {!!cell.absences[p] && (
                        <div className="text-[11px] text-slate-400">{cell.absences[p]} f</div>
                      )}
                    </td>
                  ))}
                  <td
                    className={`px-2 py-2 text-center font-semibold tabular-nums ${
                      o?.average != null && o.average < rules.passingAverage
                        ? o.complete
                          ? "text-rose-600"
                          : "text-amber-600"
                        : o?.complete
                          ? "text-slate-900"
                          : "text-slate-400"
                    }`}
                  >
                    {formatScore(o?.average) || "–"}
                  </td>
                  <td className="px-4 py-2">{o ? <StatusBadge status={o.status} /> : <span className="text-slate-400">Não cursa</span>}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {row.notes && <p className="mt-4 text-sm text-amber-700">{row.notes}</p>}
      <p className="mt-3 text-xs text-slate-500">"f" = faltas no bimestre, já descontadas as compensadas.</p>
    </Modal>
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

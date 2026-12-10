import { useCallback, useEffect, useState } from "react";
import { Pencil, Plus, Trash2, UserPlus, X } from "lucide-react";
import type { Gradebook } from "../bindings/Gradebook";
import type { GradingRules } from "../bindings/GradingRules";
import type { Subject } from "../bindings/Subject";
import { api } from "../lib/api";
import { formatPercent, formatScore, parseNumber } from "../lib/format";
import { ConfirmButton } from "./ConfirmButton";
import { EditableCell } from "./EditableCell";
import { buttonClass } from "./Modal";
import { StatusBadge } from "./StatusBadge";

type Props = {
  subjectId: number;
  rules: GradingRules;
  /** Executa uma ação; mostra o erro e relança se falhar. */
  run: <T>(action: () => Promise<T>) => Promise<T>;
  onEditSubject: (subject: Subject) => void;
  onDeleteSubject: (id: number) => void;
};

export function GradebookView({ subjectId, rules, run, onEditSubject, onDeleteSubject }: Props) {
  const [book, setBook] = useState<Gradebook | null>(null);
  const [newStudent, setNewStudent] = useState("");

  const reload = useCallback(
    () => run(() => api.getGradebook(subjectId)).then(setBook),
    [run, subjectId],
  );

  useEffect(() => {
    setBook(null);
    reload().catch(() => {});
  }, [reload, rules]);

  /** Executa uma alteração e recarrega o diário (médias são recalculadas no Rust). */
  const mutate = async (action: () => Promise<unknown>) => {
    await run(action);
    await reload();
  };

  /** Converte o texto digitado em nota e falha com mensagem amigável se for inválido. */
  const score = (raw: string) => {
    const n = parseNumber(raw);
    if (n === undefined) return run(() => Promise.reject("Digite um número, ex.: 7,5"));
    return n;
  };

  if (!book) return <div className="p-10 text-slate-400">Carregando…</div>;

  const { subject, assessments, rows } = book;
  const resitEnabled = rules.resit.kind === "enabled";
  const maxAbsences = subject.totalClasses
    ? Math.floor(subject.totalClasses * (1 - rules.minAttendance) + 1e-9)
    : null;

  const finals = rows
    .filter((r) => r.outcome.status !== "pending")
    .map((r) => r.outcome.finalAverage ?? r.outcome.average)
    .filter((v): v is number => v != null);
  const count = (...s: string[]) => rows.filter((r) => s.includes(r.outcome.status)).length;

  async function addStudents() {
    // Aceita colar uma lista de chamada inteira, um nome por linha.
    const names = newStudent.split(/\r?\n/).map((n) => n.trim()).filter(Boolean);
    if (!names.length) return;
    await mutate(async () => {
      for (const name of names) await api.addStudent(subject.id, name);
    });
    setNewStudent("");
  }

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-start justify-between gap-4 border-b border-slate-200 bg-white px-8 py-6">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-slate-900">{subject.name}</h1>
          <p className="mt-1 text-sm text-slate-500">
            {subject.term || "Sem período"}
            {" · "}
            {subject.totalClasses
              ? `${subject.totalClasses} aulas (máx. ${maxAbsences} faltas)`
              : "frequência não controlada"}
          </p>
        </div>
        <div className="flex gap-1">
          <button className={buttonClass.ghost} onClick={() => onEditSubject(subject)}>
            <Pencil size={15} /> Editar
          </button>
          <ConfirmButton
            className={buttonClass.ghost}
            confirmLabel="Excluir tudo?"
            onConfirm={() => onDeleteSubject(subject.id)}
          >
            <Trash2 size={15} /> Excluir
          </ConfirmButton>
        </div>
      </header>

      <div className="flex-1 overflow-auto px-8 py-6">
        <div className="mb-6 grid grid-cols-2 gap-3 md:grid-cols-5">
          <Stat label="Alunos" value={rows.length} />
          <Stat
            label="Média da turma"
            value={finals.length ? formatScore(finals.reduce((a, b) => a + b, 0) / finals.length) : "—"}
          />
          <Stat label="Aprovados" value={count("approved", "approvedAfterResit")} tone="emerald" />
          <Stat label="Recuperação" value={count("inResit")} tone="amber" />
          <Stat label="Reprovados" value={count("failedByGrade", "failedByAttendance")} tone="rose" />
        </div>

        <div className="overflow-x-auto rounded-xl bg-white shadow-sm ring-1 ring-slate-200">
          <table className="w-full border-collapse text-sm">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50/80 text-xs font-medium text-slate-500">
                <th className="min-w-44 px-4 py-2 text-left">Aluno</th>
                {assessments.map((a) => (
                  <th key={a.id} className="group w-20 min-w-20 px-1 py-1.5 align-top">
                    <div className="relative">
                      <EditableCell
                        value={a.name}
                        ariaLabel="Nome da avaliação"
                        className="font-semibold text-slate-700"
                        onCommit={(name) =>
                          mutate(() => api.updateAssessment(a.id, { name, weight: a.weight }))
                        }
                      />
                      <ConfirmButton
                        title="Excluir avaliação"
                        confirmLabel="Excluir?"
                        className="absolute -top-1 -right-1 hidden rounded-md bg-white px-1 text-slate-400 shadow-sm ring-1 ring-slate-200 group-hover:block hover:text-rose-600"
                        onConfirm={() => mutate(() => api.deleteAssessment(a.id))}
                      >
                        <X size={12} />
                      </ConfirmButton>
                    </div>
                    <div className="flex items-center justify-center text-[11px] font-normal text-slate-400">
                      peso
                      <EditableCell
                        value={formatScore(a.weight)}
                        ariaLabel="Peso"
                        className="w-12! px-1! py-0.5!"
                        onCommit={async (raw) => {
                          const weight = await score(raw);
                          await mutate(() => api.updateAssessment(a.id, { name: a.name, weight: weight ?? 0 }));
                        }}
                      />
                    </div>
                  </th>
                ))}
                <th className="w-10 px-1 py-2">
                  <button
                    title="Adicionar avaliação"
                    className="rounded-md p-1.5 text-slate-500 transition hover:bg-brand-50 hover:text-brand-700"
                    onClick={() =>
                      mutate(() =>
                        api.addAssessment(subject.id, {
                          name: `Av. ${assessments.length + 1}`,
                          weight: 1,
                        }),
                      )
                    }
                  >
                    <Plus size={16} />
                  </button>
                </th>
                {subject.totalClasses > 0 && (
                  <>
                    <th className="w-16 px-1 py-2">Faltas</th>
                    <th className="w-16 px-1 py-2">Freq.</th>
                  </>
                )}
                <th className="w-16 px-1 py-2">Média</th>
                {resitEnabled && (
                  <>
                    <th className="w-16 px-1 py-2">Rec.</th>
                    <th className="w-16 px-1 py-2">Final</th>
                  </>
                )}
                <th className="w-36 px-3 py-2 text-left">Situação</th>
                <th className="w-10" />
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {rows.map((r) => {
                const o = r.outcome;
                const canResit = o.status === "inResit" || r.resitScore != null;
                const lowAttendance = o.attendance != null && o.attendance < rules.minAttendance;
                return (
                  <tr key={r.student.id} className="group transition hover:bg-slate-50/60">
                    <td className="px-2 py-1">
                      <EditableCell
                        align="left"
                        value={r.student.name}
                        ariaLabel="Nome do aluno"
                        onCommit={(name) => mutate(() => api.renameStudent(r.student.id, name))}
                      />
                    </td>
                    {assessments.map((a, i) => (
                      <td key={a.id} className="px-1 py-1">
                        <EditableCell
                          value={formatScore(r.scores[i])}
                          placeholder="–"
                          ariaLabel={`Nota de ${r.student.name} em ${a.name}`}
                          onCommit={async (raw) => {
                            const value = await score(raw);
                            await mutate(() => api.setGrade(a.id, r.student.id, value));
                          }}
                        />
                      </td>
                    ))}
                    <td />
                    {subject.totalClasses > 0 && (
                      <>
                        <td className="px-1 py-1">
                          <EditableCell
                            value={String(r.absences)}
                            ariaLabel={`Faltas de ${r.student.name}`}
                            onCommit={async (raw) => {
                              const n = await score(raw);
                              await mutate(() =>
                                api.setAbsences(subject.id, r.student.id, Math.max(0, Math.round(n ?? 0))),
                              );
                            }}
                          />
                        </td>
                        <td
                          className={`px-2 text-center tabular-nums ${lowAttendance ? "font-medium text-rose-600" : "text-slate-500"}`}
                          title={o.absencesLeft != null ? `Pode faltar mais ${o.absencesLeft}` : undefined}
                        >
                          {formatPercent(o.attendance)}
                        </td>
                      </>
                    )}
                    <td
                      className={`px-2 text-center font-semibold tabular-nums ${o.complete ? "text-slate-900" : "text-slate-400"}`}
                      title={o.complete ? undefined : "Média parcial (faltam notas)"}
                    >
                      {formatScore(o.average) || "—"}
                    </td>
                    {resitEnabled && (
                      <>
                        <td className="px-1 py-1">
                          {canResit ? (
                            <EditableCell
                              value={formatScore(r.resitScore)}
                              placeholder="–"
                              ariaLabel={`Recuperação de ${r.student.name}`}
                              onCommit={async (raw) => {
                                const value = await score(raw);
                                await mutate(() => api.setResit(subject.id, r.student.id, value));
                              }}
                            />
                          ) : (
                            <div className="text-center text-slate-300">—</div>
                          )}
                        </td>
                        <td className="px-2 text-center font-semibold tabular-nums text-slate-900">
                          {formatScore(o.finalAverage) || <span className="text-slate-300">—</span>}
                        </td>
                      </>
                    )}
                    <td className="px-3">
                      <StatusBadge status={o.status} />
                    </td>
                    <td className="pr-2">
                      <ConfirmButton
                        title="Remover aluno"
                        confirmLabel="Remover?"
                        className="invisible rounded-md p-1.5 text-xs text-slate-400 group-hover:visible hover:bg-slate-100 hover:text-rose-600"
                        onConfirm={() => mutate(() => api.removeStudent(subject.id, r.student.id))}
                      >
                        <Trash2 size={15} />
                      </ConfirmButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>

          <div className="flex items-start gap-2 border-t border-slate-100 px-4 py-3">
            <UserPlus size={16} className="mt-2 shrink-0 text-slate-400" />
            <textarea
              rows={1}
              value={newStudent}
              onChange={(e) => setNewStudent(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  addStudents().catch(() => {});
                }
              }}
              placeholder="Adicionar aluno… (Enter para salvar; cole uma lista para adicionar vários)"
              className="field-sizing-content max-h-40 flex-1 resize-none rounded-md px-2 py-1.5 text-sm outline-none placeholder:text-slate-400 focus:bg-slate-50"
            />
          </div>
        </div>

        {rows.length === 0 && assessments.length === 0 && (
          <p className="mt-6 text-center text-sm text-slate-500">
            Comece adicionando alunos e avaliações. As médias e a situação são calculadas
            automaticamente conforme as <strong>Regras de avaliação</strong>.
          </p>
        )}
      </div>
    </div>
  );
}

function Stat({
  label,
  value,
  tone,
}: {
  label: string;
  value: string | number;
  tone?: "emerald" | "amber" | "rose";
}) {
  const color = {
    emerald: "text-emerald-600",
    amber: "text-amber-600",
    rose: "text-rose-600",
  }[tone ?? "emerald"];
  return (
    <div className="rounded-xl bg-white px-4 py-3 shadow-sm ring-1 ring-slate-200">
      <div className="text-xs font-medium text-slate-500">{label}</div>
      <div className={`mt-1 text-2xl font-semibold tabular-nums ${tone ? color : "text-slate-900"}`}>
        {value}
      </div>
    </div>
  );
}

import { BookOpen, FileUp, GraduationCap, Plus, SlidersHorizontal, Users } from "lucide-react";
import type { SchoolClass } from "../bindings/SchoolClass";
import type { Subject } from "../bindings/Subject";

export type View =
  | { kind: "subject"; id: number }
  | { kind: "class"; id: number }
  | { kind: "rules" }
  | { kind: "empty" };

const itemClass = (active: boolean) =>
  `flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm transition ${
    active ? "bg-brand-50 font-medium text-brand-700" : "text-slate-600 hover:bg-slate-100 hover:text-slate-900"
  }`;

export function Sidebar({
  classes,
  subjects,
  view,
  onSelect,
  onNewSubject,
  onImport,
}: {
  classes: SchoolClass[];
  subjects: Subject[];
  view: View;
  onSelect: (view: View) => void;
  onNewSubject: () => void;
  onImport: () => void;
}) {
  const loose = subjects.filter((s) => s.classId == null);
  const byTerm = new Map<string, Subject[]>();
  for (const s of loose) {
    const key = s.term || "Sem período";
    byTerm.set(key, [...(byTerm.get(key) ?? []), s]);
  }
  // A turma "aberta" é a selecionada ou a dona da disciplina selecionada.
  const openClass =
    view.kind === "class"
      ? view.id
      : view.kind === "subject"
        ? subjects.find((s) => s.id === view.id)?.classId
        : null;

  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-slate-200 bg-white">
      <div className="flex items-center gap-2.5 px-5 py-5">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-brand-600 text-white shadow-sm">
          <GraduationCap size={20} />
        </div>
        <span className="text-lg font-semibold tracking-tight text-slate-900">EduCalc</span>
      </div>

      <div className="space-y-2 px-3">
        <button
          onClick={onImport}
          className="flex w-full items-center gap-2 rounded-lg bg-brand-600 px-3 py-2 text-sm font-medium text-white shadow-sm transition hover:bg-brand-700"
        >
          <FileUp size={16} /> Importar boletim / mapão
        </button>
        <button
          onClick={onNewSubject}
          className="flex w-full items-center gap-2 rounded-lg border border-dashed border-slate-300 px-3 py-2 text-sm font-medium text-slate-600 transition hover:border-brand-500 hover:bg-brand-50 hover:text-brand-700"
        >
          <Plus size={16} /> Nova disciplina
        </button>
      </div>

      <nav className="mt-4 flex-1 space-y-5 overflow-y-auto px-3 pb-4">
        {classes.length > 0 && (
          <div>
            <div className="px-3 pb-1.5 text-xs font-semibold tracking-wide text-slate-400 uppercase">Turmas</div>
            {classes.map((c) => (
              <div key={c.id}>
                <button
                  onClick={() => onSelect({ kind: "class", id: c.id })}
                  className={itemClass(view.kind === "class" && view.id === c.id)}
                  title={`${c.name} · ${c.year}`}
                >
                  <Users size={16} className="shrink-0 opacity-70" />
                  <span className="truncate">{c.name}</span>
                </button>
                {openClass === c.id && (
                  <div className="my-1 ml-5 border-l border-slate-200 pl-2">
                    {subjects
                      .filter((s) => s.classId === c.id)
                      .sort((a, b) => a.id - b.id)
                      .map((s) => (
                        <button
                          key={s.id}
                          onClick={() => onSelect({ kind: "subject", id: s.id })}
                          className={`${itemClass(view.kind === "subject" && view.id === s.id)} py-1.5! text-xs!`}
                          title={s.name}
                        >
                          <span className="truncate">{s.name}</span>
                        </button>
                      ))}
                  </div>
                )}
              </div>
            ))}
          </div>
        )}

        {[...byTerm].map(([term, list]) => (
          <div key={term}>
            <div className="px-3 pb-1.5 text-xs font-semibold tracking-wide text-slate-400 uppercase">{term}</div>
            {list.map((s) => (
              <button
                key={s.id}
                onClick={() => onSelect({ kind: "subject", id: s.id })}
                className={itemClass(view.kind === "subject" && view.id === s.id)}
              >
                <BookOpen size={16} className="shrink-0 opacity-70" />
                <span className="truncate">{s.name}</span>
              </button>
            ))}
          </div>
        ))}
      </nav>

      <div className="border-t border-slate-200 p-3">
        <button onClick={() => onSelect({ kind: "rules" })} className={itemClass(view.kind === "rules")}>
          <SlidersHorizontal size={16} /> Regras de avaliação
        </button>
      </div>
    </aside>
  );
}

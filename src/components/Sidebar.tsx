import { BookOpen, GraduationCap, Plus, SlidersHorizontal } from "lucide-react";
import type { Subject } from "../bindings/Subject";

export type View = { kind: "subject"; id: number } | { kind: "rules" } | { kind: "empty" };

export function Sidebar({
  subjects,
  view,
  onSelect,
  onNewSubject,
}: {
  subjects: Subject[];
  view: View;
  onSelect: (view: View) => void;
  onNewSubject: () => void;
}) {
  const byTerm = new Map<string, Subject[]>();
  for (const s of subjects) {
    const key = s.term || "Sem período";
    byTerm.set(key, [...(byTerm.get(key) ?? []), s]);
  }

  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-slate-200 bg-white">
      <div className="flex items-center gap-2.5 px-5 py-5">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-brand-600 text-white shadow-sm">
          <GraduationCap size={20} />
        </div>
        <span className="text-lg font-semibold tracking-tight text-slate-900">EduCalc</span>
      </div>

      <div className="px-3">
        <button
          onClick={onNewSubject}
          className="flex w-full items-center gap-2 rounded-lg border border-dashed border-slate-300 px-3 py-2 text-sm font-medium text-slate-600 transition hover:border-brand-500 hover:bg-brand-50 hover:text-brand-700"
        >
          <Plus size={16} /> Nova disciplina
        </button>
      </div>

      <nav className="mt-4 flex-1 space-y-5 overflow-y-auto px-3 pb-4">
        {[...byTerm].map(([term, list]) => (
          <div key={term}>
            <div className="px-3 pb-1.5 text-xs font-semibold tracking-wide text-slate-400 uppercase">
              {term}
            </div>
            {list.map((s) => {
              const active = view.kind === "subject" && view.id === s.id;
              return (
                <button
                  key={s.id}
                  onClick={() => onSelect({ kind: "subject", id: s.id })}
                  className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm transition ${
                    active
                      ? "bg-brand-50 font-medium text-brand-700"
                      : "text-slate-600 hover:bg-slate-100 hover:text-slate-900"
                  }`}
                >
                  <BookOpen size={16} className="shrink-0 opacity-70" />
                  <span className="truncate">{s.name}</span>
                </button>
              );
            })}
          </div>
        ))}
      </nav>

      <div className="border-t border-slate-200 p-3">
        <button
          onClick={() => onSelect({ kind: "rules" })}
          className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm transition ${
            view.kind === "rules"
              ? "bg-brand-50 font-medium text-brand-700"
              : "text-slate-600 hover:bg-slate-100 hover:text-slate-900"
          }`}
        >
          <SlidersHorizontal size={16} /> Regras de avaliação
        </button>
      </div>
    </aside>
  );
}

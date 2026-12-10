import { useCallback, useEffect, useState } from "react";
import { AlertCircle, GraduationCap, Plus, X } from "lucide-react";
import type { GradingRules } from "./bindings/GradingRules";
import type { Subject } from "./bindings/Subject";
import { GradebookView } from "./components/GradebookView";
import { buttonClass } from "./components/Modal";
import { RulesView } from "./components/RulesView";
import { Sidebar, type View } from "./components/Sidebar";
import { SubjectDialog } from "./components/SubjectDialog";
import { api, errorMessage } from "./lib/api";

type Dialog = { kind: "new" } | { kind: "edit"; subject: Subject } | null;

export default function App() {
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [rules, setRules] = useState<GradingRules | null>(null);
  const [view, setView] = useState<View>({ kind: "empty" });
  const [dialog, setDialog] = useState<Dialog>(null);
  const [error, setError] = useState<string | null>(null);
  /** Incrementado para forçar o diário aberto a recarregar. */
  const [version, setVersion] = useState(0);

  /** Executa uma chamada ao backend; em caso de erro mostra o aviso e relança. */
  const run = useCallback(async <T,>(action: () => Promise<T>): Promise<T> => {
    try {
      return await action();
    } catch (e) {
      setError(errorMessage(e));
      throw e;
    }
  }, []);

  useEffect(() => {
    Promise.all([run(api.listSubjects), run(api.getRules)])
      .then(([list, r]) => {
        setSubjects(list);
        setRules(r);
        if (list[0]) setView({ kind: "subject", id: list[0].id });
      })
      .catch(() => {});
  }, [run]);

  useEffect(() => {
    if (!error) return;
    const t = setTimeout(() => setError(null), 6000);
    return () => clearTimeout(t);
  }, [error]);

  const refreshSubjects = () => run(api.listSubjects).then(setSubjects);

  async function deleteSubject(id: number) {
    await run(() => api.deleteSubject(id));
    const list = await run(api.listSubjects);
    setSubjects(list);
    setView(list[0] ? { kind: "subject", id: list[0].id } : { kind: "empty" });
  }

  return (
    <div className="flex h-full">
      <Sidebar
        subjects={subjects}
        view={view}
        onSelect={setView}
        onNewSubject={() => setDialog({ kind: "new" })}
      />

      <main className="min-w-0 flex-1">
        {view.kind === "rules" && rules && (
          <RulesView
            rules={rules}
            onSave={async (r) => {
              await api.setRules(r);
              setRules(await run(api.getRules));
            }}
          />
        )}
        {view.kind === "subject" && rules && (
          <GradebookView
            key={`${view.id}-${version}`}
            subjectId={view.id}
            rules={rules}
            run={run}
            onEditSubject={(subject) => setDialog({ kind: "edit", subject })}
            onDeleteSubject={(id) => deleteSubject(id).catch(() => {})}
          />
        )}
        {view.kind === "empty" && (
          <div className="flex h-full flex-col items-center justify-center gap-4 text-center">
            <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-brand-50 text-brand-600">
              <GraduationCap size={32} />
            </div>
            <div>
              <h1 className="text-xl font-semibold text-slate-900">Bem-vindo ao EduCalc</h1>
              <p className="mt-1 text-sm text-slate-500">
                Crie uma disciplina para lançar notas e frequência.
              </p>
            </div>
            <button className={buttonClass.primary} onClick={() => setDialog({ kind: "new" })}>
              <Plus size={16} /> Nova disciplina
            </button>
          </div>
        )}
      </main>

      {dialog && (
        <SubjectDialog
          initial={dialog.kind === "edit" ? dialog.subject : undefined}
          onClose={() => setDialog(null)}
          onSave={async (input) => {
            if (dialog.kind === "edit") {
              await run(() => api.updateSubject(dialog.subject.id, input));
              await refreshSubjects();
              setVersion((v) => v + 1); // recarrega com a nova carga horária
            } else {
              const created = await run(() => api.createSubject(input));
              await refreshSubjects();
              setView({ kind: "subject", id: created.id });
            }
          }}
        />
      )}

      {error && (
        <div className="fixed right-6 bottom-6 z-50 flex max-w-md items-start gap-3 rounded-xl bg-white px-4 py-3 text-sm shadow-lg ring-1 ring-rose-200">
          <AlertCircle size={18} className="mt-0.5 shrink-0 text-rose-500" />
          <span className="flex-1 text-slate-700">{error}</span>
          <button onClick={() => setError(null)} className="text-slate-400 hover:text-slate-600">
            <X size={16} />
          </button>
        </div>
      )}
    </div>
  );
}

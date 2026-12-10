import { useCallback, useEffect, useState } from "react";
import { AlertCircle, FileUp, GraduationCap, Loader2, Plus, X } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import type { GradingRules } from "./bindings/GradingRules";
import type { ImportReport } from "./bindings/ImportReport";
import type { SchoolClass } from "./bindings/SchoolClass";
import type { Subject } from "./bindings/Subject";
import { ClassView } from "./components/ClassView";
import { GradebookView } from "./components/GradebookView";
import { ImportResult } from "./components/ImportResult";
import { buttonClass } from "./components/Modal";
import { RulesView } from "./components/RulesView";
import { Sidebar, type View } from "./components/Sidebar";
import { SubjectDialog } from "./components/SubjectDialog";
import { api, errorMessage } from "./lib/api";

type Dialog = { kind: "new" } | { kind: "edit"; subject: Subject } | null;

export default function App() {
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [classes, setClasses] = useState<SchoolClass[]>([]);
  const [rules, setRules] = useState<GradingRules | null>(null);
  const [view, setView] = useState<View>({ kind: "empty" });
  const [dialog, setDialog] = useState<Dialog>(null);
  const [error, setError] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [reports, setReports] = useState<ImportReport[] | null>(null);
  /** Incrementado para forçar a tela aberta a recarregar. */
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

  const refresh = useCallback(async () => {
    const [s, c] = await Promise.all([run(api.listSubjects), run(api.listClasses)]);
    setSubjects(s);
    setClasses(c);
    return { subjects: s, classes: c };
  }, [run]);

  /** Primeira tela útil: uma turma, senão uma disciplina, senão boas-vindas. */
  const firstView = (c: SchoolClass[], s: Subject[]): View =>
    c[0] ? { kind: "class", id: c[0].id } : s[0] ? { kind: "subject", id: s[0].id } : { kind: "empty" };

  useEffect(() => {
    Promise.all([refresh(), run(api.getRules)])
      .then(([{ subjects: s, classes: c }, r]) => {
        setRules(r);
        setView(firstView(c, s));
      })
      .catch(() => {});
  }, [refresh, run]);

  useEffect(() => {
    if (!error) return;
    const t = setTimeout(() => setError(null), 8000);
    return () => clearTimeout(t);
  }, [error]);

  async function importFiles() {
    const picked = await open({
      multiple: true,
      title: "Importar boletim (PDF) ou mapão (Excel)",
      filters: [{ name: "Boletim ou mapão", extensions: ["pdf", "xlsx"] }],
    });
    const paths = picked == null ? [] : Array.isArray(picked) ? picked : [picked];
    if (!paths.length) return;
    setImporting(true);
    try {
      const result = await run(() => api.importFiles(paths));
      await refresh();
      setReports(result);
      if (result[0]) setView({ kind: "class", id: result[0].classId });
      setVersion((v) => v + 1);
    } catch {
      // erro já exibido
    } finally {
      setImporting(false);
    }
  }

  async function afterDelete() {
    const { subjects: s, classes: c } = await refresh();
    setView(firstView(c, s));
  }

  return (
    <div className="flex h-full">
      <Sidebar
        classes={classes}
        subjects={subjects}
        view={view}
        onSelect={setView}
        onNewSubject={() => setDialog({ kind: "new" })}
        onImport={() => importFiles().catch(() => {})}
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
        {view.kind === "class" && rules && (
          <ClassView
            key={`${view.id}-${version}`}
            classId={view.id}
            rules={rules}
            run={run}
            onOpenSubject={(id) => setView({ kind: "subject", id })}
            onDeleteClass={(id) =>
              run(() => api.deleteClass(id))
                .then(afterDelete)
                .catch(() => {})
            }
          />
        )}
        {view.kind === "subject" && rules && (
          <GradebookView
            key={`${view.id}-${version}`}
            subjectId={view.id}
            rules={rules}
            run={run}
            onEditSubject={(subject) => setDialog({ kind: "edit", subject })}
            onDeleteSubject={(id) =>
              run(() => api.deleteSubject(id))
                .then(afterDelete)
                .catch(() => {})
            }
          />
        )}
        {view.kind === "empty" && (
          <div className="flex h-full flex-col items-center justify-center gap-4 text-center">
            <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-brand-50 text-brand-600">
              <GraduationCap size={32} />
            </div>
            <div>
              <h1 className="text-xl font-semibold text-slate-900">Bem-vindo ao EduCalc</h1>
              <p className="mt-1 max-w-sm text-sm text-slate-500">
                Importe o boletim em lote (PDF) da turma para ver médias, matérias no vermelho e
                frequência de cada aluno.
              </p>
            </div>
            <div className="flex gap-2">
              <button className={buttonClass.primary} onClick={() => importFiles().catch(() => {})}>
                <FileUp size={16} /> Importar boletim / mapão
              </button>
              <button className={buttonClass.secondary} onClick={() => setDialog({ kind: "new" })}>
                <Plus size={16} /> Disciplina manual
              </button>
            </div>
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
              await refresh();
              setVersion((v) => v + 1); // recarrega com a nova carga horária
            } else {
              const created = await run(() => api.createSubject(input));
              await refresh();
              setView({ kind: "subject", id: created.id });
            }
          }}
        />
      )}

      {reports && <ImportResult reports={reports} onClose={() => setReports(null)} />}

      {importing && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/20 backdrop-blur-sm">
          <div className="flex items-center gap-3 rounded-xl bg-white px-5 py-4 text-sm font-medium text-slate-700 shadow-xl">
            <Loader2 size={18} className="animate-spin text-brand-600" />
            Importando arquivos…
          </div>
        </div>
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

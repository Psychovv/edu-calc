import { CheckCircle2, Info } from "lucide-react";
import type { ImportReport } from "../bindings/ImportReport";
import { Modal, buttonClass } from "./Modal";

export function ImportResult({
  reports,
  onClose,
}: {
  reports: ImportReport[];
  onClose: () => void;
}) {
  return (
    <Modal title="Importação concluída" onClose={onClose}>
      <div className="space-y-4">
        {reports.map((r, i) => (
          <div key={i} className="rounded-xl bg-slate-50 p-4 ring-1 ring-slate-200">
            <div className="flex items-center gap-2 font-medium text-slate-900">
              <CheckCircle2 size={18} className="text-emerald-600" />
              {r.kind === "boletim" ? "Boletim" : "Mapão"} · {r.className}
            </div>
            <p className="mt-1 text-sm text-slate-600">
              {r.students} alunos ({r.newStudents} novos) · {r.subjects} disciplinas
            </p>
            {r.warnings.length > 0 && (
              <ul className="mt-3 space-y-1.5 text-sm text-slate-600">
                {r.warnings.map((w, j) => (
                  <li key={j} className="flex gap-2">
                    <Info size={15} className="mt-0.5 shrink-0 text-slate-400" />
                    <span>{w}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        ))}
        <div className="flex justify-end">
          <button className={buttonClass.primary} onClick={onClose}>
            Ver turma
          </button>
        </div>
      </div>
    </Modal>
  );
}

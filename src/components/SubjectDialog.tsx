import { useState } from "react";
import type { Subject } from "../bindings/Subject";
import type { SubjectInput } from "../bindings/SubjectInput";
import { Field, Modal, buttonClass, inputClass } from "./Modal";

export function SubjectDialog({
  initial,
  onSave,
  onClose,
}: {
  initial?: Subject;
  onSave: (input: SubjectInput) => Promise<void>;
  onClose: () => void;
}) {
  const [name, setName] = useState(initial?.name ?? "");
  const [term, setTerm] = useState(initial?.term ?? defaultTerm());
  const [totalClasses, setTotalClasses] = useState(String(initial?.totalClasses ?? ""));
  const [saving, setSaving] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      await onSave({ name, term, totalClasses: Math.max(0, parseInt(totalClasses, 10) || 0) });
      onClose();
    } catch {
      // O erro já foi exibido por quem chamou.
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal title={initial ? "Editar disciplina" : "Nova disciplina"} onClose={onClose}>
      <form onSubmit={submit} className="space-y-4">
        <Field label="Nome">
          <input
            autoFocus
            className={inputClass}
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Ex.: Matemática — 9º ano A"
          />
        </Field>
        <div className="grid grid-cols-2 gap-4">
          <Field label="Período">
            <input className={inputClass} value={term} onChange={(e) => setTerm(e.target.value)} />
          </Field>
          <Field label="Total de aulas" hint="Deixe 0 para não controlar frequência.">
            <input
              type="number"
              min={0}
              className={inputClass}
              value={totalClasses}
              onChange={(e) => setTotalClasses(e.target.value)}
              placeholder="0"
            />
          </Field>
        </div>
        <div className="flex justify-end gap-2 pt-2">
          <button type="button" className={buttonClass.secondary} onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className={buttonClass.primary} disabled={saving || !name.trim()}>
            Salvar
          </button>
        </div>
      </form>
    </Modal>
  );
}

function defaultTerm() {
  const now = new Date();
  return `${now.getFullYear()}.${now.getMonth() < 6 ? 1 : 2}`;
}

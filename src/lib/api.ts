// Chamadas tipadas aos comandos Rust (src-tauri/src/commands.rs).
// Os tipos vêm de src/bindings, gerados a partir do Rust: rode `npm run bindings`
// depois de mudar uma struct em crates/edu-core.
import { invoke } from "@tauri-apps/api/core";
import type { Assessment } from "../bindings/Assessment";
import type { ClassPanel } from "../bindings/ClassPanel";
import type { CouncilDecision } from "../bindings/CouncilDecision";
import type { ImportReport } from "../bindings/ImportReport";
import type { SchoolClass } from "../bindings/SchoolClass";
import type { AssessmentInput } from "../bindings/AssessmentInput";
import type { Gradebook } from "../bindings/Gradebook";
import type { GradingRules } from "../bindings/GradingRules";
import type { Student } from "../bindings/Student";
import type { Subject } from "../bindings/Subject";
import type { SubjectInput } from "../bindings/SubjectInput";

export const api = {
  getRules: () => invoke<GradingRules>("get_rules"),
  setRules: (rules: GradingRules) => invoke<void>("set_rules", { rules }),

  listSubjects: () => invoke<Subject[]>("list_subjects"),
  createSubject: (input: SubjectInput) => invoke<Subject>("create_subject", { input }),
  updateSubject: (id: number, input: SubjectInput) =>
    invoke<Subject>("update_subject", { id, input }),
  deleteSubject: (id: number) => invoke<void>("delete_subject", { id }),

  getGradebook: (subjectId: number) => invoke<Gradebook>("get_gradebook", { subjectId }),

  addStudent: (subjectId: number, name: string) =>
    invoke<Student>("add_student", { subjectId, name }),
  renameStudent: (id: number, name: string) => invoke<void>("rename_student", { id, name }),
  removeStudent: (subjectId: number, studentId: number) =>
    invoke<void>("remove_student", { subjectId, studentId }),

  addAssessment: (subjectId: number, input: AssessmentInput) =>
    invoke<Assessment>("add_assessment", { subjectId, input }),
  updateAssessment: (id: number, input: AssessmentInput) =>
    invoke<void>("update_assessment", { id, input }),
  deleteAssessment: (id: number) => invoke<void>("delete_assessment", { id }),

  setGrade: (assessmentId: number, studentId: number, score: number | null) =>
    invoke<void>("set_grade", { assessmentId, studentId, score }),
  setAbsences: (subjectId: number, studentId: number, absences: number) =>
    invoke<void>("set_absences", { subjectId, studentId, absences }),
  setResit: (subjectId: number, studentId: number, score: number | null) =>
    invoke<void>("set_resit", { subjectId, studentId, score }),

  listClasses: () => invoke<SchoolClass[]>("list_classes"),
  getClassPanel: (classId: number) => invoke<ClassPanel>("get_class_panel", { classId }),
  deleteClass: (id: number) => invoke<void>("delete_class", { id }),
  setDecision: (classId: number, studentId: number, decision: CouncilDecision | null) =>
    invoke<void>("set_decision", { classId, studentId, decision }),
  importFiles: (paths: string[]) => invoke<ImportReport[]>("import_files", { paths }),
};

/** Mensagem legível de um erro vindo do Rust (ou de qualquer outro lugar). */
export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Erro inesperado.";
}

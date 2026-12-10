import type { Status } from "../bindings/Status";

const styles: Record<Status, { label: string; className: string }> = {
  pending: { label: "Em andamento", className: "bg-slate-100 text-slate-600 ring-slate-200" },
  approved: { label: "Aprovado", className: "bg-emerald-50 text-emerald-700 ring-emerald-200" },
  inResit: { label: "Recuperação", className: "bg-amber-50 text-amber-700 ring-amber-200" },
  approvedAfterResit: {
    label: "Aprovado (rec.)",
    className: "bg-emerald-50 text-emerald-700 ring-emerald-200",
  },
  failedByGrade: { label: "Reprovado", className: "bg-rose-50 text-rose-700 ring-rose-200" },
  failedByAttendance: {
    label: "Reprovado (faltas)",
    className: "bg-rose-50 text-rose-700 ring-rose-200",
  },
};

export function statusLabel(status: Status): string {
  return styles[status].label;
}

export function StatusBadge({ status }: { status: Status }) {
  const { label, className } = styles[status];
  return (
    <span
      className={`inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset ${className}`}
    >
      {label}
    </span>
  );
}

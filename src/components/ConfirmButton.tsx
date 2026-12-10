import { useEffect, useState, type ReactNode } from "react";

/** Botão de ação destrutiva: o primeiro clique pede confirmação. */
export function ConfirmButton({
  onConfirm,
  children,
  confirmLabel = "Confirmar?",
  className = "",
  title,
}: {
  onConfirm: () => void;
  children: ReactNode;
  confirmLabel?: string;
  className?: string;
  title?: string;
}) {
  const [armed, setArmed] = useState(false);

  useEffect(() => {
    if (!armed) return;
    const t = setTimeout(() => setArmed(false), 3000);
    return () => clearTimeout(t);
  }, [armed]);

  return (
    <button
      type="button"
      title={title}
      onClick={() => (armed ? (setArmed(false), onConfirm()) : setArmed(true))}
      className={`${className} ${armed ? "bg-rose-600 text-white hover:bg-rose-700" : ""}`}
    >
      {armed ? confirmLabel : children}
    </button>
  );
}

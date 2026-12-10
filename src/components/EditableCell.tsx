import { useEffect, useRef, useState } from "react";

type Props = {
  value: string;
  /** Recebe o texto digitado. Se lançar erro, o valor volta ao anterior. */
  onCommit: (raw: string) => Promise<void> | void;
  placeholder?: string;
  align?: "left" | "center";
  className?: string;
  disabled?: boolean;
  ariaLabel?: string;
};

/**
 * Campo que parece texto e vira input ao focar. Salva no blur ou Enter;
 * Esc desfaz. Enter também desce para a célula de baixo, como numa planilha.
 */
export function EditableCell({
  value,
  onCommit,
  placeholder,
  align = "center",
  className = "",
  disabled,
  ariaLabel,
}: Props) {
  const [draft, setDraft] = useState(value);
  const ref = useRef<HTMLInputElement>(null);

  useEffect(() => setDraft(value), [value]);

  async function commit() {
    if (draft === value) return;
    try {
      await onCommit(draft);
    } catch {
      setDraft(value);
    }
  }

  function moveDown(input: HTMLInputElement) {
    const cell = input.closest("td,th");
    const row = cell?.parentElement;
    if (!cell || !row) return;
    const index = Array.from(row.children).indexOf(cell);
    const next = row.nextElementSibling?.children[index]?.querySelector("input");
    (next as HTMLInputElement | null)?.focus();
  }

  return (
    <input
      ref={ref}
      value={draft}
      disabled={disabled}
      placeholder={placeholder}
      aria-label={ariaLabel}
      onChange={(e) => setDraft(e.target.value)}
      onFocus={(e) => e.target.select()}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.currentTarget.blur();
          moveDown(e.currentTarget);
        } else if (e.key === "Escape") {
          setDraft(value);
          requestAnimationFrame(() => ref.current?.blur());
        }
      }}
      className={`w-full rounded-md border border-transparent bg-transparent px-2 py-1.5 outline-none transition placeholder:text-slate-300 hover:border-slate-200 focus:border-brand-500 focus:bg-white focus:ring-2 focus:ring-brand-100 disabled:cursor-not-allowed disabled:hover:border-transparent ${
        align === "center" ? "text-center tabular-nums" : "text-left"
      } ${className}`}
    />
  );
}

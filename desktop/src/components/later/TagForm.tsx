import { useState } from "react";
import { tr } from "../../lang";
import { tagName } from "../../laterFilter";

/** 新しいタグの名前の入力と「追加」。日本語入力の確定の Enter では追加しない */
export function TagForm({ onAdd, error }: { onAdd: (name: string) => boolean; error?: (name: string) => string | null }) {
  const [draft, setDraft] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <form
      className="later-tag-form"
      onSubmit={(e) => {
        e.preventDefault();
        const name = tagName(draft);
        if (!name) return;
        setProblem(error?.(name) ?? null);
        if (onAdd(name)) setDraft("");
      }}
    >
      <input
        className="text-input" value={draft} placeholder={tr("新しいタグ", "New tag")} aria-label={tr("新しいタグ", "New tag")} aria-invalid={!!problem}
        onChange={(e) => { setDraft(e.target.value); setProblem(null); }}
        onKeyDown={(e) => e.key === "Enter" && e.nativeEvent.isComposing && e.preventDefault()}
      />
      <button type="submit" className="secondary">{tr("追加", "Add")}</button>
      {problem && <span className="field-error" role="alert">{problem}</span>}
    </form>
  );
}

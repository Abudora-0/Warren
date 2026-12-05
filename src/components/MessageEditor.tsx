import { useEffect, useRef } from "react";

interface Props {
  value: string;
  /** Line numbers to mark, counted from zero. */
  flagged: number[];
  disabled?: boolean;
  onChange: (value: string) => void;
}

/** A textarea cannot style single lines, so a copy of the text behind it carries the marks. */
export function MessageEditor({ value, flagged, disabled, onChange }: Props) {
  const input = useRef<HTMLTextAreaElement>(null);

  // Start at the end of the subject, not before its first letter.
  useEffect(() => {
    const end = input.current!.value.split("\n", 1)[0].length;
    input.current!.setSelectionRange(end, end);
  }, []);

  return (
    <div className="editor">
      <div className="editor__marks mono" aria-hidden="true">
        {value.split("\n").map((line, number) => (
          <div key={number} className={flagged.includes(number) ? "editor__flagged" : undefined}>
            <span>{line || " "}</span>
          </div>
        ))}
      </div>
      <textarea
        ref={input}
        className="editor__input mono"
        aria-label="Commit message"
        spellCheck={false}
        autoFocus
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );
}

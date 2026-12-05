import "./TrailerEditor.css";

interface Props {
  value: string;
  isTrailer: (line: string) => boolean;
  onChange: (value: string) => void;
}

// A textarea can't style single lines, so a mirror underneath draws the text.
export function TrailerEditor({ value, isTrailer, onChange }: Props) {
  return (
    <div className="trailer-editor">
      <div className="trailer-editor__mirror" aria-hidden="true">
        {value.split("\n").map((line, index) => (
          <div key={index} className={isTrailer(line) ? "trailer-editor__flagged" : undefined}>
            {line || " "}
          </div>
        ))}
      </div>
      <textarea
        aria-label="Commit message"
        spellCheck={false}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
    </div>
  );
}

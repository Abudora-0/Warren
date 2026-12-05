import "./Segmented.css";

interface Props<T extends string> {
  label: string;
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  mono?: boolean;
}

export function Segmented<T extends string>({ label, options, value, onChange, mono }: Props<T>) {
  return (
    <div className={mono ? "segmented segmented--mono" : "segmented"} role="group" aria-label={label}>
      {options.map((option) => (
        <button
          type="button"
          key={option.value}
          aria-pressed={option.value === value}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export const BRANCH_OPTIONS = [
  { value: "main", label: "main" },
  { value: "master", label: "master" },
] as const;

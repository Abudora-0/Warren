import "./Switch.css";

interface Props {
  title: string;
  note: string;
  checked: boolean;
  disabled?: boolean;
  onChange?: (checked: boolean) => void;
}

export function SwitchRow({ title, note, checked, disabled, onChange }: Props) {
  return (
    <div className="switch-row">
      <div>
        <div className="switch-row__title">{title}</div>
        <div className="switch-row__note muted">{note}</div>
      </div>
      <button
        className="switch"
        role="switch"
        aria-checked={checked}
        aria-label={title}
        disabled={disabled}
        onClick={() => onChange?.(!checked)}
      />
    </div>
  );
}

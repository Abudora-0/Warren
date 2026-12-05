import { useEffect, useRef } from "react";
import type { Tick } from "../lib/changes";

interface Props {
  tick: Tick;
  label: string;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export function Checkbox({ tick, label, disabled, onChange }: Props) {
  const input = useRef<HTMLInputElement>(null);

  // `indeterminate` exists only as a DOM property.
  useEffect(() => {
    if (input.current) input.current.indeterminate = tick === "some";
  }, [tick]);

  return (
    <input
      ref={input}
      type="checkbox"
      className="check"
      aria-label={label}
      checked={tick === "all"}
      disabled={disabled}
      onChange={() => onChange(tick !== "all")}
    />
  );
}

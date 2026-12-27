import { Fragment, type ReactNode } from "react";
import { BackButton } from "../../components/BackButton";
import "./Init.css";

const STEPS = ["Choose folder", "Details", "Dig in"];

export function InitLayout({ step, children }: { step: 1 | 2 | 3; children: ReactNode }) {
  return (
    <div className="init">
      <BackButton />
      <ol className="steps" aria-label="Progress">
        {STEPS.map((label, index) => {
          const number = index + 1;
          const state = number < step ? "done" : number === step ? "current" : "todo";
          return (
            <Fragment key={label}>
              {index > 0 && <li className="steps__line" aria-hidden="true" />}
              <li
                className={`steps__item steps__item--${state}`}
                aria-current={state === "current" ? "step" : undefined}
              >
                <span className="steps__number">{number}</span>
                {label}
              </li>
            </Fragment>
          );
        })}
      </ol>
      {children}
    </div>
  );
}

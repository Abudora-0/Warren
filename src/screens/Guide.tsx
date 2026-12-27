import type { ReactNode } from "react";
import { BackButton } from "../components/BackButton";
import { api } from "../lib/ipc";
import { plural } from "../lib/format";
import { useAccounts } from "../state/accounts";
import { digIn } from "../state/init";
import { useRepos } from "../state/repos";
import { useRouter } from "../state/router";
import { useSettings } from "../state/settings";
import "./Guide.css";

interface StepProps {
  number: number;
  title: string;
  done?: boolean;
  children: ReactNode;
}

function Step({ number, title, done, children }: StepProps) {
  return (
    <li className="card guide__step" data-done={done}>
      <span className="guide__number" role="img" aria-label={done ? "Done" : `Step ${number}`}>
        {done ? "✓" : number}
      </span>
      <div>
        <h2 className="card__title">{title}</h2>
        {children}
      </div>
    </li>
  );
}

const DAILY = [
  ["Change your files", "Work in any editor. Warren notices by itself."],
  ["Commit", "Open the repo, tick the files, write one line about what you did, and commit."],
  ["Push", "Sends your commits to GitHub. The button lights up when there is something to send."],
  ["Pull", "Brings down work done elsewhere. Do this first when you sit down at a second PC."],
];

const WORDS = [
  ["Repo", "A project folder that git keeps a history of."],
  ["Commit", "A saved step in that history."],
  ["Remote", "The copy of the repo on GitHub or another server."],
  ["Push and pull", "Send your commits to the remote, or get the ones you do not have."],
  ["Fetch", "Ask the remote what is new without changing your files."],
  ["Branch", "A separate line of work inside one repo."],
];

export function Guide() {
  const go = useRouter((s) => s.go);
  const { git, roots, repos, pickAndWatch } = useRepos();
  const { accounts, signIn, starting, start } = useAccounts();
  const offline = useSettings((s) => s.settings.offline);

  const signInNow = () => {
    go({ screen: "settings" });
    // Settings shows the code to type on GitHub.
    if (!signIn && !starting) void start();
  };

  return (
    <div className="guide">
      <BackButton />
      <header>
        <h1 className="page-title">Getting started</h1>
        <p className="muted">Five steps from a folder on this PC to a project on GitHub.</p>
      </header>

      <ol className="guide__steps">
        <Step number={1} title="Have git installed" done={Boolean(git && !git.problem)}>
          <p>Warren works through git. Without it nothing can be read or saved.</p>
          {git?.problem && (
            <button className="btn" onClick={() => void api.openGitDownload()}>
              Get git for Windows
            </button>
          )}
        </Step>

        <Step number={2} title="Show Warren your projects" done={roots.length > 0}>
          <p>
            Pick the folder that holds your projects. Warren finds every repo inside it
            {roots.length > 0 && `, and has found ${plural(repos.length, "repo")} so far`}.
          </p>
          <button className="btn" onClick={() => void pickAndWatch()}>
            {roots.length > 0 ? "Add another folder" : "Add a folder"}
          </button>
        </Step>

        <Step number={3} title="Sign in to GitHub" done={accounts.length > 0}>
          {accounts.length > 0 ? (
            <p>Signed in as {accounts.map((account) => account.login).join(", ")}.</p>
          ) : (
            <>
              <p>
                Warren opens GitHub in your browser and shows a short code. Type the code there,
                approve Warren, and come back. Your password is never typed into Warren.
              </p>
              <button className="btn btn--cta" disabled={offline} onClick={signInNow}>
                Sign in with GitHub
              </button>
              {offline && <p className="muted">Turn off Work offline in Settings first.</p>}
            </>
          )}
        </Step>

        <Step
          number={4}
          title="Put a project on GitHub"
          done={repos.some((repo) => repo.remote?.host === "github.com")}
        >
          <p>
            Open a repo that is only on this PC and press <strong>Publish to GitHub</strong>. You
            choose the name and who can see it, and Warren shows each command before it runs.
          </p>
          <p>A folder that is not a repo yet becomes one first.</p>
          <div className="guide__actions">
            <button className="btn" onClick={() => go({ screen: "map" })}>
              Show my repos
            </button>
            <button className="btn" onClick={digIn}>
              New repo from a folder
            </button>
          </div>
        </Step>

        <Step number={5} title="Keep it up to date">
          <dl className="guide__list">
            {DAILY.map(([word, means]) => (
              <div key={word}>
                <dt>{word}</dt>
                <dd>{means}</dd>
              </div>
            ))}
          </dl>
        </Step>
      </ol>

      <section className="card guide__words">
        <h2 className="card__title">Words you will see</h2>
        <dl className="guide__list">
          {WORDS.map(([word, means]) => (
            <div key={word}>
              <dt>{word}</dt>
              <dd>{means}</dd>
            </div>
          ))}
        </dl>
      </section>

      <p className="muted guide__tip">
        Getting around: the buttons on the left switch screens. Back sits above each title, and Esc,
        Alt+Left or the back button on your mouse do the same.
      </p>
    </div>
  );
}

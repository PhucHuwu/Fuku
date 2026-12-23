import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Connection, type Event, type Job, type ProjectView } from "../api";
import { currentStep, describe, reachable, STEPS, type Step } from "../logic";
import { Problem, Spinner } from "../ui";
import { connectionName } from "./Connection";
import { ContentStep } from "./Content";
import { ExportStep } from "./Export";
import { OutlineStep } from "./Outline";
import { QuestionsStep } from "./Questions";
import { SourcesStep } from "./Sources";

/** What every step gets from the document around it. */
export type StepProps = {
  view: ProjectView;
  /** Name of the AI service, to say where documents are sent. */
  service: string;
  /** The agent is at work. */
  busy: boolean;
  /** Section the agent is writing. */
  writing: string | null;
  reload: () => Promise<void>;
  start: (job: Job) => Promise<void>;
  go: (step: Step) => void;
  /** Runs something and shows its error. Tells whether it worked. */
  attempt: (work: () => Promise<unknown>) => Promise<boolean>;
};

export function ProjectScreen({ id, connection, onLeave }: { id: string; connection: Connection; onLeave: () => void }) {
  const [view, setView] = useState<ProjectView | null>(null);
  const [step, setStep] = useState<Step>("sources");
  const [busy, setBusy] = useState(false);
  const [event, setEvent] = useState<Event | null>(null);
  const [section, setSection] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  const opened = useRef(false);

  const reload = useCallback(async () => {
    const next = await api.project(id);
    setView(next);
    if (!opened.current) setStep(currentStep(next.project));
    opened.current = true;
  }, [id]);

  const attempt = useCallback(async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
      return true;
    } catch (error) {
      setProblem(String(error));
      return false;
    }
  }, []);

  useEffect(() => {
    void attempt(reload);
    const stop = api.onProgress((project, next) => {
      if (project !== id) return;
      setEvent(next);
      if (next.kind === "writing") setSection(next.section);
      if (next.kind !== "reading") void attempt(reload);
      if (next.kind === "asked" && next.count > 0) setStep("questions");
      if (next.kind === "outlined") setStep("outline");
      if (next.kind === "writing") setStep((now) => (now === "outline" ? "content" : now));
    });
    return () => void stop.then((stop) => stop());
  }, [id, reload, attempt]);

  // The agent goes on when the user leaves this screen and comes back.
  useEffect(() => {
    let timer: number | undefined;
    const look = async () => {
      const running = (await api.runningJob()) === id;
      setBusy(running);
      if (running) timer = window.setTimeout(look, 1000);
      else void attempt(reload);
    };
    void look();
    return () => window.clearTimeout(timer);
  }, [id, reload, attempt]);

  const start = async (job: Job) => {
    setEvent(null);
    setSection(job.step === "rewrite" ? job.section : null);
    setBusy(true);
    await attempt(() => api.startJob(id, job));
    setBusy(false);
    await reload().catch(() => undefined);
  };

  if (!view) return problem ? <Problem onClose={onLeave}>{problem}</Problem> : null;
  const { project } = view;
  const writing = busy ? section : null;
  const props: StepProps = { view, service: connectionName(connection), busy, writing, reload, start, go: setStep, attempt };
  return (
    <div className="workspace">
      <nav className="steps">
        <button className="quiet" onClick={onLeave}>
          ← Tất cả tài liệu
        </button>
        <h1>{project.name}</h1>
        <ol>
          {STEPS.map(({ id, title }) => (
            <li key={id}>
              <button className={id === step ? "step now" : "step"} aria-current={id === step ? "step" : undefined} disabled={!reachable(project, id) && id !== step} onClick={() => setStep(id)}>
                {title}
              </button>
            </li>
          ))}
        </ol>
      </nav>
      <main className="stage">
        {busy && (
          <div className="notice working" role="status">
            <Spinner />
            <div>{event ? describe(event) : "AI đang bắt đầu…"}</div>
            <button onClick={() => void api.cancel()}>Dừng</button>
          </div>
        )}
        {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
        {step === "sources" && <SourcesStep {...props} />}
        {step === "questions" && <QuestionsStep {...props} />}
        {step === "outline" && <OutlineStep {...props} />}
        {step === "content" && <ContentStep {...props} />}
        {step === "export" && <ExportStep {...props} />}
      </main>
    </div>
  );
}

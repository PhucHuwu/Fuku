import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, type ReactNode, type TextareaHTMLAttributes } from "react";

/** A text box that is as tall as its text. */
export function TextArea({ value, min = 2, ...rest }: { value: string; min?: number } & Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "value">) {
  const lines = value.split("\n").reduce((sum, line) => sum + Math.max(1, Math.ceil(line.length / 90)), 0);
  return <textarea rows={Math.max(min, lines)} value={value} {...rest} />;
}

export function Problem({ children, onClose }: { children: ReactNode; onClose?: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => box.current?.scrollIntoView({ block: "nearest" }), [children]);
  return (
    <div className="notice problem" role="alert" ref={box}>
      <div>{children}</div>
      {onClose && (
        <button className="quiet" onClick={onClose}>
          Đóng
        </button>
      )}
    </div>
  );
}

export function Spinner() {
  return <span className="spinner" aria-hidden />;
}

/** Saves what the user typed when they go somewhere else or close the window. `save` should do nothing if nothing changed. */
export function useSaveOnLeave(save: () => Promise<unknown>) {
  const latest = useRef(save);
  latest.current = save;
  useEffect(() => {
    // The window closes when this has finished.
    const stop = getCurrentWindow().onCloseRequested(async () => void (await latest.current()));
    return () => {
      void stop.then((stop) => stop());
      void latest.current();
    };
  }, []);
}

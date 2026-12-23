import { useCallback, useEffect, useState } from "react";
import { api, type ConnectionView } from "./api";
import { ConnectionScreen } from "./screens/Connection";
import { Home } from "./screens/Home";
import { ProjectScreen } from "./screens/Project";
import { Problem } from "./ui";

type Place = { at: "home" } | { at: "connection" } | { at: "project"; id: string };

export function App() {
  const [place, setPlace] = useState<Place | null>(null);
  const [connection, setConnection] = useState<ConnectionView | null>(null);
  const [problem, setProblem] = useState("");

  const load = useCallback(async () => {
    try {
      const found = await api.connection();
      setConnection(found);
      // Only at the start: after a failed check the user must stay and see why.
      setPlace((now) => now ?? { at: found.connection ? "home" : "connection" });
    } catch (error) {
      setProblem(String(error));
    }
  }, []);
  useEffect(() => {
    void load();
  }, [load]);

  if (!connection || !place) return problem ? <Problem>{problem}</Problem> : null;
  const home = () => setPlace({ at: "home" });
  if (place.at === "connection" || !connection.connection) {
    return <ConnectionScreen view={connection} onChange={load} onDone={connection.connection ? home : undefined} />;
  }
  if (place.at === "project") {
    return <ProjectScreen key={place.id} id={place.id} connection={connection.connection} onLeave={home} />;
  }
  return <Home connection={connection.connection} onOpen={(id) => setPlace({ at: "project", id })} onConnection={() => setPlace({ at: "connection" })} />;
}

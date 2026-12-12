import { useEffect, useState } from "react";
import { type AdbVersion, errorMessage, getAdbVersion } from "./lib/api";
import "./App.css";

type AdbState =
  { kind: "loading" } | { kind: "ready"; version: AdbVersion } | { kind: "error"; message: string };

function formatVersion(v: AdbVersion): string {
  return v.platformTools ? `${v.adb} (Platform-Tools ${v.platformTools})` : v.adb;
}

function App() {
  const [adb, setAdb] = useState<AdbState>({ kind: "loading" });

  useEffect(() => {
    let active = true;
    getAdbVersion()
      .then((version) => {
        if (active) setAdb({ kind: "ready", version });
      })
      .catch((error: unknown) => {
        if (active) setAdb({ kind: "error", message: errorMessage(error) });
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <main className="container">
      <h1>ShotHop</h1>
      <p className="tagline">Take a screenshot on your phone. Paste it on your PC.</p>
      <p className="status" role="status" aria-live="polite">
        {adb.kind === "loading" && "Checking the bundled adb..."}
        {adb.kind === "ready" && (
          <>
            Bundled adb version{" "}
            <strong data-testid="adb-version">{formatVersion(adb.version)}</strong>
          </>
        )}
        {adb.kind === "error" && <span className="error">Could not run adb: {adb.message}</span>}
      </p>
    </main>
  );
}

export default App;

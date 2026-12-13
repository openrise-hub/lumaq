import { StrictMode, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { AreaSelectorOverlay } from "./components/AreaSelectorOverlay";
import { createDefaultBridge } from "./lib/bridge";
import type { AreaRegion } from "./types/lumaq";
import "./styles.css";

function AreaSelectorWindow() {
  const bridge = useMemo(() => createDefaultBridge(), []);
  const [bounds, setBounds] = useState<{
    monitorWidth: number;
    monitorHeight: number;
    initialRegion: AreaRegion;
  } | null>(null);

  useEffect(() => {
    document.documentElement.dataset.overlay = "area";
    let cancelled = false;
    void Promise.all([bridge.getConfig(), bridge.getMonitors()]).then(
      ([cfg, mons]) => {
        if (cancelled) {
          return;
        }
        const active = mons[cfg.target.monitorIndex] ?? mons[0];
        const monitorWidth = active?.width ?? window.screen.width ?? 1920;
        const monitorHeight = active?.height ?? window.screen.height ?? 1080;
        setBounds({
          monitorWidth,
          monitorHeight,
          initialRegion: cfg.target.region ?? {
            x: 120,
            y: 80,
            width: 1280,
            height: 720,
          },
        });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [bridge]);

  if (!bounds) {
    return null;
  }

  return (
    <AreaSelectorOverlay
      monitorWidth={bounds.monitorWidth}
      monitorHeight={bounds.monitorHeight}
      initialRegion={bounds.initialRegion}
      onConfirm={(region) => {
        void bridge.completeAreaSelection(region);
      }}
      onCancel={() => {
        void bridge.cancelAreaSelection();
      }}
    />
  );
}

const isAreaOverlay =
  typeof window !== "undefined" &&
  new URLSearchParams(window.location.search).get("overlay") === "area";

const rootEl = document.getElementById("root");
if (rootEl) {
  createRoot(rootEl).render(
    <StrictMode>
      {isAreaOverlay ? <AreaSelectorWindow /> : <App />}
    </StrictMode>,
  );
}

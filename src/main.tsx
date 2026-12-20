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
    backdropUrl: string | null;
  } | null>(null);

  useEffect(() => {
    document.documentElement.dataset.overlay = "area";
    let cancelled = false;
    void Promise.all([
      bridge.getAreaOverlayContext(),
      bridge.getConfig(),
      bridge.getMonitors(),
    ]).then(([ctx, cfg, mons]) => {
      if (cancelled) {
        return;
      }
      const active = mons[cfg.target.monitorIndex] ?? mons[0];
      const monitorWidth =
        ctx?.monitorWidth ?? active?.width ?? window.screen.width ?? 1920;
      const monitorHeight =
        ctx?.monitorHeight ?? active?.height ?? window.screen.height ?? 1080;
      const backdropUrl = ctx?.backdropPath
        ? bridge.resolveMediaUrl(ctx.backdropPath)
        : null;
      setBounds({
        monitorWidth,
        monitorHeight,
        backdropUrl,
        initialRegion: ctx?.initialRegion ??
          cfg.target.region ?? {
            x: Math.round(monitorWidth * 0.2),
            y: Math.round(monitorHeight * 0.2),
            width: Math.round(monitorWidth * 0.6),
            height: Math.round(monitorHeight * 0.6),
          },
      });
    });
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
      backdropUrl={bounds.backdropUrl}
      onConfirm={(region, startImmediately) => {
        void bridge.completeAreaSelection(region, startImmediately);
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

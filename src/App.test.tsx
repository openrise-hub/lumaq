import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createAgent } from "@ui-sdk/react/agent";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { createPreviewBridge } from "./lib/bridge";

const agent = createAgent();

describe("Lumaq Studio", () => {
  it("opens on-screen area selector directly on click, switches to window mode, and validates filename prefix in Settings", async () => {
    const user = userEvent.setup();
    render(<App bridge={createPreviewBridge()} />);

    await screen.findByText('Display 1 (Studio 27")');

    await user.click(screen.getByRole("button", { name: /Select Area/i }));
    await screen.findByRole("dialog", { name: "Screen area selector" });
    await user.click(screen.getByRole("button", { name: "1:1" }));
    await user.click(screen.getByRole("button", { name: /Use Area/i }));
    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: "Screen area selector" }),
      ).toBeNull();
    });
    expect(screen.getByText("On-screen region")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: /Window/i }));
    expect(screen.getByText("lumaq - Visual Studio Code (1440x900)")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Settings" }));
    const prefixInput = await screen.findByLabelText("Filename prefix");
    await user.clear(prefixInput);
    await user.type(prefixInput, "../bad");
    expect(
      screen.getAllByText(
        "Prefix cannot contain path separators, '..', or reserved characters.",
      ).length,
    ).toBeGreaterThanOrEqual(1);
    await user.click(
      screen.getByRole("button", { name: "Close settings dialog" }),
    );
    expect(
      screen.getByRole("button", { name: /Start Recording/i }).hasAttribute(
        "disabled",
      ),
    ).toBe(true);
  });

  it("changes folder in Settings, takes screenshot, and toggles mini mode", async () => {
    const user = userEvent.setup();
    const bridge = createPreviewBridge();
    const revealSpy = vi.spyOn(bridge, "revealInFolder");
    const compactSpy = vi.spyOn(bridge, "setCompactMode");

    render(<App bridge={bridge} />);
    await screen.findByText('Display 1 (Studio 27")');

    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(
      await screen.findByRole("button", { name: "Choose output folder" }),
    );
    await screen.findAllByText("./recordings/Demos");

    await user.click(
      screen.getByRole("button", { name: "Reveal output folder" }),
    );
    expect(revealSpy).toHaveBeenCalledWith(null);

    await user.click(
      screen.getByRole("button", { name: "Close settings dialog" }),
    );

    await user.click(screen.getByRole("button", { name: "Take screenshot" }));
    await screen.findByText("Screenshot saved");

    await user.click(
      screen.getByRole("button", { name: "Switch to mini mode" }),
    );
    await screen.findByRole("region", { name: "Compact recorder controls" });
    expect(compactSpy).toHaveBeenCalledWith(true);

    await user.click(
      screen.getByRole("button", { name: "Expand to full studio" }),
    );
    await screen.findByRole("heading", { name: "Lumaq" });
    expect(compactSpy).toHaveBeenCalledWith(false);
  });

  it("runs recording lifecycle with post-stop actions, library reveal, trim, and delete", async () => {
    const user = userEvent.setup();
    const bridge = createPreviewBridge();
    const revealSpy = vi.spyOn(bridge, "revealInFolder");
    const initialConfig = await bridge.getConfig();
    initialConfig.output.countdownSeconds = 0;
    await bridge.updateConfig(initialConfig);

    render(<App bridge={bridge} />);
    await screen.findByText('Display 1 (Studio 27")');

    await user.click(screen.getByRole("button", { name: /Start Recording/i }));
    await screen.findByRole("toolbar", { name: "Recording controls" });

    await user.click(screen.getByRole("button", { name: /Pause/i }));
    await screen.findByRole("button", { name: /Resume/i });

    await user.click(screen.getByRole("button", { name: /Resume/i }));
    await screen.findByRole("button", { name: /Pause/i });

    await user.click(screen.getByRole("button", { name: /Stop/i }));
    await waitFor(() => {
      expect(
        screen.queryByRole("toolbar", { name: "Recording controls" }),
      ).toBeNull();
    });

    await screen.findByText("Recording saved");
    await user.click(screen.getByRole("button", { name: "View in Library" }));

    expect(screen.getByText("3 clips in output directory")).toBeTruthy();
    const savedRecordings = await bridge.listRecordings();
    expect(savedRecordings[0]?.name).not.toContain("..");

    await user.click(screen.getByRole("button", { name: /Reveal in folder/i }));
    expect(revealSpy).toHaveBeenCalledWith(savedRecordings[0]?.path);

    await user.click(screen.getByRole("button", { name: /Trim clip/i }));
    await screen.findByText("Trim & Export Clip");
    await user.click(
      screen.getByRole("button", { name: /Export trimmed clip/i }),
    );
    await screen.findByText("4 clips in output directory");

    await user.click(screen.getByRole("button", { name: /Delete clip/i }));
    await screen.findByRole("button", { name: /Remove permanently/i });
    await user.click(
      screen.getByRole("button", { name: /Remove permanently/i }),
    );
    await screen.findByText("3 clips in output directory");
  });

  it("shows FFmpeg onboarding alert when FFmpeg is unavailable", async () => {
    render(<App bridge={createPreviewBridge({ ffmpegInstalled: false })} />);
    await screen.findByText("FFmpeg not found on system PATH");
    expect(
      screen.getByRole("button", { name: /Start Recording/i }).hasAttribute(
        "disabled",
      ),
    ).toBe(true);
  });

  it("exposes named controls to ui-sdk agent bridge", async () => {
    render(<App bridge={createPreviewBridge()} />);
    await screen.findByText('Display 1 (Studio 27")');
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    const components = agent
      .snapshot()
      .filter(
        (entry) =>
          !entry.offPage &&
          entry.component !== "more" &&
          entry.component !== "closed",
      );
    for (const entry of components) {
      expect(
        entry.label,
        `${entry.component} ${entry.ref} has no accessible name`,
      ).toBeTruthy();
    }

    const labels = components.map((entry) => entry.label);
    for (const expected of [
      "Capture preset",
      "Take screenshot",
      "Settings",
      "Start Recording",
    ]) {
      expect(labels, `${expected} missing from snapshot`).toContain(expected);
    }

    const result = await agent.act({
      steps: [{ ref: "Capture preset", action: "setValue", args: ["GIF (15p)"] }],
    });
    expect(result.ok, result.error?.message).toBe(true);
  });
});

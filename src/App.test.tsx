import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createAgent } from "@ui-sdk/react/agent";
import { describe, expect, it } from "vitest";
import { App } from "./App";
import { createPreviewBridge } from "./lib/bridge";

const agent = createAgent();

describe("Lumaq Studio", () => {
  it("renders studio controls, switches capture modes, and validates filename prefix", async () => {
    const user = userEvent.setup();
    render(<App bridge={createPreviewBridge()} />);

    await screen.findByText('Display 1 (Studio 27")');

    await user.click(screen.getByRole("radio", { name: /Custom Area/i }));
    expect(screen.getByText("Visual Bounds Preview")).toBeTruthy();

    await user.click(screen.getByRole("radio", { name: /Window/i }));
    expect(screen.getByText("Target window")).toBeTruthy();

    const prefixInput = screen.getByLabelText("Filename prefix");
    await user.clear(prefixInput);
    await user.type(prefixInput, "../bad");
    expect(
      screen.getAllByText(
        "Prefix cannot contain path separators, '..', or reserved characters.",
      ).length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      screen.getByRole("button", { name: /Start Recording/i }).hasAttribute(
        "disabled",
      ),
    ).toBe(true);
  });

  it("runs recording lifecycle from start through pause, resume, stop, library trim, and delete", async () => {
    const user = userEvent.setup();
    const bridge = createPreviewBridge();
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

    await user.click(screen.getByRole("tab", { name: /Recordings Library/i }));
    expect(screen.getByText("3 clips in output directory")).toBeTruthy();
    const savedRecordings = await bridge.listRecordings();
    expect(savedRecordings[0]?.name).not.toContain("..");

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
      "Capture mode",
      "Output format",
      "Quality preset",
      "Filename prefix",
      "Start Recording",
    ]) {
      expect(labels, `${expected} missing from snapshot`).toContain(expected);
    }

    const result = await agent.act({
      steps: [
        { ref: "Filename prefix", action: "setValue", args: ["Studio_Take"] },
        { ref: "Output format", action: "setValue", args: ["WebM"] },
      ],
    });
    expect(result.ok, result.error?.message).toBe(true);
    expect(
      (screen.getByLabelText("Filename prefix") as HTMLInputElement).value,
    ).toBe("Studio_Take");
  });
});

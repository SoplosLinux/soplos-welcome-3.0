import { get, writable } from "svelte/store";
import { tick } from "svelte";
import { invoke } from "@tauri-apps/api/core";

export const isRunning = writable(false);
export const terminalLines = writable<string[]>([]);
// Whether the terminal output box is expanded. Lives here (not in
// TerminalOutput.svelte) so the toggle button can sit next to a view's own
// action buttons instead of being pinned under the terminal box itself.
export const terminalExpanded = writable(false);
// Real progress fraction (0-1), as apt, flatpak or the download say it (read in
// src-tauri/src/utils/progress.rs), or null when the current step gives no
// percentage — the bar falls back to an indeterminate animation in that case
// instead of pretending to know.
export const progressFraction = writable<number | null>(null);

// True for a moment after a job ends well: the bar is shown full, so even a job
// that takes no time (removing a Flatpak) is seen to end. It does not hold
// isRunning, so the next job can start at once.
export const justFinished = writable(false);
const FINISHED_MS = 900;
let finishedTimer: ReturnType<typeof setTimeout> | undefined;

function showFinished(success: boolean) {
  clearTimeout(finishedTimer);
  justFinished.set(success);
  if (success) finishedTimer = setTimeout(() => justFinished.set(false), FINISHED_MS);
}

interface JobStatus {
  running: boolean;
  success: boolean;
  output: string;
  waitingConfirmation: boolean;
  progress: number | null;
}

function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// Scrolls the terminal panel into view the first time it actually has
// content to show. It can't run at job start (terminalExpanded=true isn't
// enough — the panel is only mounted once terminalLines.length > 0, so the
// element doesn't exist yet), and afterUpdate-based edge detection inside
// TerminalOutput.svelte missed jobs fast enough to flip isRunning back to
// false before a render tick observed it running — instant local AppImage
// installs with no apt/download progress lines are exactly that case.
let scrolledForCurrentJob = false;

async function scrollToTerminal() {
  await tick();
  requestAnimationFrame(() => {
    const el = document.getElementById("job-terminal-anchor");
    const container = document.getElementById("main-scroll");
    if (el && container) {
      const targetTop = el.getBoundingClientRect().top - container.getBoundingClientRect().top + container.scrollTop;
      // No "smooth": WebKitGTK's animated scrollTo can crash the WebProcess
      // on VM software rendering (same class of issue as the DMA-BUF
      // renderer workaround in main.rs).
      container.scrollTo({ top: targetTop });
    }
  });
}

function applyOutput(output: string, base: string[] = []) {
  if (!output) {
    return;
  }
  const lines = output.split("\n").filter((line) => line.trim().length > 0);
  if (!scrolledForCurrentJob && lines.length > 0) {
    scrolledForCurrentJob = true;
    scrollToTerminal();
  }
  terminalLines.set([...base, ...lines]);
}

// Starts the job (a fast call that only spawns a background thread in Rust
// and returns immediately) then polls for its status every 300ms — each
// poll is itself a fast, non-blocking lookup. The backend streams stdout/stderr
// into the job's output line by line as the process runs, so each poll can
// show live progress instead of only revealing output once the job is done.
// `append` keeps whatever the previous job left in the terminal and adds this
// job's output below it, so a multi-part update (apt/snap/flatpak-system as
// root, then user Flatpaks unprivileged) reads as one continuous log.
export async function runTracked(
  command: string,
  args?: Record<string, unknown>,
  options?: { append?: boolean },
): Promise<boolean> {
  // Only one job at a time: isRunning/terminalLines/progressFraction are a
  // single shared store, not one per job, so a second job running now would
  // reset and interleave with whatever the first one is still writing to
  // the screen. Refusing to start keeps that shared state meaningful instead
  // of redesigning it to be per-job.
  if (get(isRunning)) return false;
  const base = options?.append ? get(terminalLines) : [];
  scrolledForCurrentJob = !!options?.append;
  terminalLines.set(base);
  progressFraction.set(null);
  showFinished(false);
  isRunning.set(true);
  terminalExpanded.set(true);
  try {
    const jobId = await invoke<number>(command, args);

    while (true) {
      await sleep(300);
      const status = await invoke<JobStatus>("poll_job", { jobId });
      progressFraction.set(status.progress);
      applyOutput(status.output, base);
      if (!status.running) {
        showFinished(status.success);
        return status.success;
      }
    }
  } catch (error) {
    terminalLines.set([String(error)]);
    return false;
  } finally {
    isRunning.set(false);
    progressFraction.set(null);
  }
}

// Like runTracked, but for a job started with start_update_session(): it
// pauses partway through (after `apt update`) waiting for confirmation.
// `onWaitingForConfirmation` is called at that point (to show the "N updates
// available" popup) and must resolve to what the user picked, or null to
// skip the follow-up — sent back via confirm_pending_job so the SAME
// already-authenticated pkexec process runs it (or doesn't) without a second
// password prompt either way.
//
// What the user ticked for the root-side session; the follow-up command is
// built and validated in Rust (confirm_pending_job), never sent as text.
export interface UpgradeSelection {
  aptAll: boolean;
  apt: string[];
  snap: string[];
  flatpakSystem: string[];
}

export async function runConfirmableUpdate(
  command: string,
  onWaitingForConfirmation: () => Promise<UpgradeSelection | null>,
): Promise<boolean> {
  if (get(isRunning)) return false;
  scrolledForCurrentJob = false;
  terminalLines.set([]);
  progressFraction.set(null);
  showFinished(false);
  isRunning.set(true);
  terminalExpanded.set(true);
  try {
    const jobId = await invoke<number>(command);
    let confirmed = false;

    while (true) {
      await sleep(300);
      const status = await invoke<JobStatus>("poll_job", { jobId });
      progressFraction.set(status.progress);
      applyOutput(status.output);
      if (status.waitingConfirmation && !confirmed) {
        confirmed = true;
        const selection = await onWaitingForConfirmation();
        await invoke("confirm_pending_job", { jobId, selection });
      }
      if (!status.running) {
        showFinished(status.success);
        return status.success;
      }
    }
  } catch (error) {
    terminalLines.set([String(error)]);
    return false;
  } finally {
    isRunning.set(false);
    progressFraction.set(null);
  }
}

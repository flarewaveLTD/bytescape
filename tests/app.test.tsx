// @vitest-environment jsdom
// The whole window, clicked through, with a small stand-in for the Rust side.
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "../src/App";
import type { AppEvent, CleanupSuggestion, DuplicateSet, ExtensionTotal, FileRecord, ScanMeta, ScanNode, StartPlace, StorageSettings, TrashJob } from "../src/types";

const MB = 1024 * 1024;
const SCAN: ScanMeta = {
  id: "scan-1",
  status: "complete",
  rootPath: "/home/me",
  startedAt: Date.now() - 1000,
  finishedAt: Date.now(),
  maxDepth: 40,
  includeHidden: true,
  error: null,
  outOfSpace: false,
  progress: { entriesScanned: 5, dirsScanned: 1, filesScanned: 3, bytesScanned: 6 * MB, errors: 0 }
};
const STORAGE: StorageSettings = { scanRoot: "/tmp/scans", freeBytes: 9e9, keepScans: "1d", storeBytes: 1000 };

function node(path: string, size: number, kind: ScanNode["kind"] = "file"): ScanNode {
  return { path, name: path.split("/").pop() ?? path, kind, size, totalChildren: 1, errorCount: 0, isHidden: false, hiddenCount: 0, modifiedAt: 1 };
}
const TREE: Record<string, ScanNode[]> = {
  "/home/me": [node("/home/me/Movies", 5 * MB, "directory"), node("/home/me/report.pdf", MB)],
  "/home/me/Movies": [node("/home/me/Movies/holiday.mov", 5 * MB)]
};
const MOV: ExtensionTotal = { extension: "mov", category: "videos", categoryLabel: "Videos", count: 60, totalSize: 5 * MB };
const suggestion = (name: string, safe: boolean): CleanupSuggestion => {
  const path = `/home/me/${name}`;
  return { id: path, name, path, paths: [path], size: MB, reason: "why", category: "cache", safe };
};

const FILM: DuplicateSet = {
  files: ["Movies/film.mov", "Downloads/film (1).mov", "Desktop/film copy.mov"].map((name) => ({
    path: `/home/me/${name}`,
    name: name.split("/")[1] ?? "",
    size: 2 * MB
  }))
};
const PLAN: DuplicateSet = { files: ["plan.zip", "plan (2).zip"].map((name) => ({ path: `/home/me/${name}`, name, size: MB })) };

const HOME: StartPlace = { kind: "home", path: "/home/me", name: "Home folder", label: "", freeBytes: 200 * MB, totalBytes: 1000 * MB };
const disk = (letter: string, label: string, freeBytes: number): StartPlace => {
  return { kind: "disk", path: `${letter}:\\`, name: `${letter}:`, label, freeBytes, totalBytes: 1000 * MB };
};

type Answer = (args: Record<string, never>) => unknown;
let calls: Array<[string, Record<string, unknown>]> = [];
let answers: Record<string, Answer> = {};
const asked = (command: string) => calls.filter(([name]) => name === command).map(([, args]) => args);
const say = (event: AppEvent) => act(() => emit("bytescape", event));

function start(changes: Record<string, Answer> = {}) {
  answers = {
    start_places: () => [HOME],
    scans: () => [SCAN],
    storage: () => STORAGE,
    start_scan: () => SCAN,
    folder: ({ path }) => ({ scan: SCAN, node: node(path, 6 * MB, "directory"), children: TREE[path] ?? [], errors: [] }),
    suggestions: () => [suggestion("cache", true), suggestion("old.zip", false)],
    duplicates: () => [FILM, PLAN],
    needs_access: () => false,
    agents_may_trash: () => false,
    let_agents_trash: () => null,
    answer_trash: () => null,
    hidden_folders: () => null,
    file_dates: ({ paths }) => (paths as string[]).map((path) => ({ path, createdAt: 1e12, lastReadAt: 1.1e12 })),
    ...changes
  };
  render(<App />);
  return userEvent.setup();
}

beforeEach(() => {
  calls = [];
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(private readonly heard: ResizeObserverCallback) {}
      observe() {
        this.heard([{ contentRect: { width: 900, height: 600 } } as ResizeObserverEntry], this as unknown as ResizeObserver);
      }
      disconnect() {}
    }
  );
  mockIPC(
    (command, args) => {
      calls.push([command, args as Record<string, unknown>]);
      const answer = answers[command];
      if (!answer) throw new Error(`nobody answers ${command}`);
      return answer(args as Record<string, never>);
    },
    { shouldMockEvents: true }
  );
});
afterEach(async () => {
  cleanup();
  await new Promise((resolve) => setTimeout(resolve)); // the window stops listening
  clearMocks();
  vi.unstubAllGlobals();
});

test("a folder that cannot be scanned says why, and the next try works", async () => {
  let isWrong = true;
  const user = start({
    scans: () => [],
    start_scan: () => {
      if (isWrong) throw { message: "Folder not found: /nowhere", notEnoughSpace: null };
      return SCAN;
    }
  });
  await user.click(await screen.findByText("Scan home folder"));
  expect(await screen.findByText("Folder not found: /nowhere")).toBeTruthy();
  isWrong = false;
  await user.click(screen.getByText("Scan home folder"));
  await waitFor(() => expect(listed()[0]).toContain("Movies"));
  expect(screen.queryByText(/Folder not found/)).toBeNull();
  expect(asked("start_scan")[0]).toEqual({ folder: "/home/me", maxDepth: 40, includeHidden: true });
});

test("a scan that ends before its start was answered does not look as if it runs on", async () => {
  const running: ScanMeta = { ...SCAN, status: "running", finishedAt: null };
  const user = start({
    scans: () => [],
    start_scan: async () => {
      await emit("bytescape", { type: "scan-update", scan: SCAN } satisfies AppEvent);
      return running;
    }
  });
  await user.click(await screen.findByText("Scan home folder"));
  expect(await screen.findByText(/total/)).toBeTruthy();
  expect(screen.queryByText("Scanning")).toBeNull();
});

test("cleanup does not say it is all clean while it still looks", async () => {
  const user = start({ suggestions: () => new Promise(() => {}) });
  await user.click(await screen.findByTitle("Cleanup"));
  expect(await screen.findByText("Looking for what can go…")).toBeTruthy();
  expect(screen.queryByText("All cleaned up")).toBeNull();
});

test("on Windows every disk can be chosen, and a full one stands out", async () => {
  const user = start({ scans: () => [], start_places: () => [disk("C", "Windows", 50 * MB), disk("D", "", 600 * MB)] });
  expect(await screen.findByText("Scan C:")).toBeTruthy();
  const [c, d] = screen.getAllByRole("radio") as [HTMLElement, HTMLElement];
  expect(c.textContent).toBe("C: Windows50.0 MB free of 1000 MB");
  expect([c, d].map((card) => card.querySelector(".full") !== null)).toEqual([true, false]);
  await user.click(d);
  await user.click(screen.getByText("Scan D:"));
  expect(asked("start_scan")[0]?.folder).toBe("D:\\");
});

test("choosing another folder scans it right away, and closing the picker does nothing", async () => {
  let picked: string | null = null;
  const user = start({ scans: () => [], pick_folder: () => picked });
  await user.click(await screen.findByText("Choose another folder…"));
  await waitFor(() => expect(asked("pick_folder")).toHaveLength(1));
  expect(asked("start_scan")).toEqual([]);
  picked = "/work";
  await user.click(screen.getByText("Choose another folder…"));
  await waitFor(() => expect(asked("start_scan")[0]?.folder).toBe("/work"));
});

test("not enough space: another place is chosen and the scan starts there", async () => {
  let isFull = true;
  const user = start({
    scans: () => [],
    start_scan: () => {
      if (isFull) throw { message: "full", notEnoughSpace: { storagePath: "/tmp/scans", freeBytes: MB, requiredBytes: 2048 * MB } };
      return SCAN;
    },
    pick_folder: () => "/big",
    set_storage: () => ((isFull = false), { ...STORAGE, scanRoot: "/big/scans" })
  });
  await user.click(await screen.findByText("Scan home folder"));
  await user.click(await screen.findByText("Choose folder…"));
  await waitFor(() => expect(listed()[0]).toContain("Movies"));
  expect(asked("set_storage")).toEqual([{ folder: "/big" }]);
  expect(asked("start_scan")).toHaveLength(2);
});

test("progress shows while scanning, and Stop asks the scan to end", async () => {
  const running: ScanMeta = { ...SCAN, status: "running", finishedAt: null };
  const user = start({ scans: () => [running], stop_scan: () => null });
  expect(await screen.findByText("Scanning")).toBeTruthy();
  await say({ type: "scan-update", scan: { ...running, progress: { ...running.progress, entriesScanned: 1234 } } });
  expect(await screen.findByText(/1,234 files/)).toBeTruthy();
  await user.click(screen.getByText("Stop"));
  expect(asked("stop_scan")).toEqual([{ scanId: "scan-1" }]);
  expect(await screen.findByText("Stopping…")).toBeTruthy();
  await say({ type: "scan-update", scan: { ...SCAN, status: "cancelled" } });
  expect(await screen.findByText(/total/)).toBeTruthy();
});

async function trashFirst(user: ReturnType<typeof userEvent.setup>): Promise<TrashJob> {
  const row = (await screen.findByText("report.pdf")).closest<HTMLElement>(".simple-list-row");
  await user.click(row?.querySelector(".row-trash-btn") as HTMLElement);
  await waitFor(() => expect(document.querySelector(".trash-toast")).toBeTruthy());
  expect(asked("trash")).toEqual([{ scanId: "scan-1", paths: ["/home/me/report.pdf"] }]);
  expect(document.querySelector(".simple-list-row [title='report.pdf'], .simple-list-row")?.textContent).not.toContain("report.pdf");
  return JOB;
}
const JOB: TrashJob = {
  id: "job-1",
  scanId: "scan-1",
  paths: ["/home/me/report.pdf"],
  firesAt: Date.now() + 6000,
  status: "pending",
  error: null,
  freedBytes: null
};
const listed = () => [...document.querySelectorAll(".simple-list-row")].map((row) => row.textContent ?? "");

test("an item going to Trash is hidden at once, and Undo brings it back", async () => {
  const user = start({ trash: () => JOB, undo_trash: () => true });
  await trashFirst(user);
  expect(listed().join()).not.toContain("report.pdf");
  await user.click(screen.getByText("Undo"));
  await waitFor(() => expect(listed().join()).toContain("report.pdf"));
  expect(asked("undo_trash")).toEqual([{ jobId: "job-1" }]);
});

test("Undo that comes too late keeps the item hidden and says what was freed", async () => {
  const user = start({ trash: () => JOB, undo_trash: () => false });
  await trashFirst(user);
  await user.click(screen.getByText("Undo"));
  await say({ type: "trash-update", job: { ...JOB, status: "committed", freedBytes: MB } });
  expect(await screen.findByText(/empty it to free the space/)).toBeTruthy();
});

test("Advanced mode opens folders from the map", async () => {
  const user = start();
  await user.click(await screen.findByText("Advanced"));
  await user.click(await screen.findByTitle(/^Movies · 5.00 MB · click to open/));
  expect(await screen.findByTitle(/^holiday.mov/)).toBeTruthy();
  await waitFor(() => expect(document.querySelector(".detail-panel-stats")?.textContent).toContain("Created"));
});

test("files by type: a group opens, loads more, and the filter narrows it", async () => {
  const file = (index: number): FileRecord => {
    const name = `clip-${index}.mov`;
    return { path: `/${name}`, name, size: MB, modifiedAt: 1, category: "videos", extension: "mov" };
  };
  const user = start({
    file_types: () => ({
      all: { count: 63, totalSize: 6 * MB },
      categories: [{ category: "videos", label: "Videos", count: 60, totalSize: 5 * MB }],
      extensions: [MOV]
    }),
    files: ({ offset, limit }) => ({
      count: 60,
      totalSize: 5 * MB,
      files: Array.from({ length: Math.min(limit, 60 - offset) }, (_, index) => file(offset + index))
    })
  });
  await user.click(await screen.findByText("Break down by file type"));
  await user.click(await screen.findByText(".mov"));
  expect(await screen.findByText("clip-49.mov")).toBeTruthy();
  await user.click(screen.getByText(/Load more \(10 remaining\)/));
  expect(await screen.findByText("clip-59.mov")).toBeTruthy();
  expect(screen.queryByText(/Load more/)).toBeNull();
  expect(asked("files")[1]).toEqual({ scanId: "scan-1", filter: { extension: "mov", exact: true }, offset: 50, limit: 50 });
  await user.click(within(document.querySelector(".files-modal-chips") as HTMLElement).getByText("Videos"));
  await waitFor(() => expect(asked("file_types").at(-1)).toEqual({ scanId: "scan-1", filter: { category: "videos", extension: "" } }));
});

test("files by type: the View files button opens and hides the list", async () => {
  const user = start({
    file_types: () => ({ all: { count: 1, totalSize: MB }, categories: [], extensions: [{ ...MOV, count: 1 }] }),
    files: () => ({
      count: 1,
      totalSize: MB,
      files: [{ path: "/clip.mov", name: "clip.mov", size: MB, modifiedAt: 1, category: "videos", extension: "mov" }]
    })
  });
  await user.click(await screen.findByText("Break down by file type"));
  await user.click(await screen.findByText("View files"));
  expect(await screen.findByText("clip.mov")).toBeTruthy();
  await user.click(screen.getByText("Hide"));
  expect(screen.queryByText("clip.mov")).toBeNull();
});

test("cleanup ticks only what is safe and moves just that", async () => {
  const user = start({ trash: () => JOB });
  await user.click(await screen.findByTitle("Cleanup"));
  expect(await screen.findByText(/1 selected/)).toBeTruthy();
  await user.click(screen.getByText("Move to Trash"));
  expect(asked("trash")).toEqual([{ scanId: "scan-1", paths: ["/home/me/cache"] }]);
  await waitFor(() => expect(document.querySelectorAll(".cleanup-row")).toHaveLength(1));
});

async function openDuplicates(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByTitle("Cleanup"));
  await user.click(await screen.findByRole("tab", { name: /Duplicates/ }));
  await screen.findByText("film (1).mov");
}
const staying = () =>
  [...document.querySelectorAll(".duplicate-file")].filter((row) => row.querySelector(".duplicate-stays")).map((row) => row.querySelector(".duplicate-file-name")?.textContent);

test("duplicates: nothing is ticked, and all copies never includes the last one", async () => {
  const user = start({ trash: () => JOB });
  await openDuplicates(user);
  expect(screen.getByRole("tab", { name: "Duplicates 5.00 MB" })).toBeTruthy();
  expect(screen.getByText(/^0 selected/)).toBeTruthy();
  expect(screen.getByText("3 files, 2.00 MB each")).toBeTruthy();
  expect(staying()).toEqual(["film.mov", "plan.zip"]);
  await user.click(screen.getByText("Select all copies"));
  expect(screen.getByText("3 selected · 5.00 MB")).toBeTruthy();
  await user.click(screen.getByText("Move to Trash"));
  expect(asked("trash")[0]?.paths).toEqual(["/home/me/Downloads/film (1).mov", "/home/me/Desktop/film copy.mov", "/home/me/plan (2).zip"]);
  expect(await screen.findByText("No duplicates")).toBeTruthy();
});

test("duplicates: another file can be kept, and takes over the place of the first", async () => {
  const user = start({ trash: () => JOB, undo_trash: () => true });
  await openDuplicates(user);
  await user.click(screen.getByLabelText("Select /home/me/Downloads/film (1).mov"));
  await user.click(screen.getAllByText("Keep this one")[0] as HTMLElement);
  expect(staying()).toEqual(["film (1).mov", "plan.zip"]);
  expect(screen.getByText("1 selected · 2.00 MB")).toBeTruthy();
  await user.click(screen.getByText("Move to Trash"));
  expect(asked("trash")).toEqual([{ scanId: "scan-1", paths: ["/home/me/Movies/film.mov"] }]);
  await waitFor(() => expect(screen.queryByText("film.mov")).toBeNull());
  expect(staying()).toEqual(["film (1).mov", "plan.zip"]);
  await user.click(screen.getByText("Undo"));
  expect(await screen.findByText("film.mov")).toBeTruthy();
});

test("a failed move to Trash brings the files back", async () => {
  const user = start({ trash: () => JOB });
  await openDuplicates(user);
  await user.click(screen.getByLabelText("Select /home/me/plan (2).zip"));
  await user.click(screen.getByText("Move to Trash"));
  await waitFor(() => expect(screen.queryByText("plan (2).zip")).toBeNull());
  await say({ type: "trash-update", job: { ...JOB, status: "failed", error: "no" } });
  expect(await screen.findByText("plan (2).zip")).toBeTruthy();
});

test("suggestions do not wait for duplicates", async () => {
  let finish = (_: DuplicateSet[]) => {};
  const user = start({ duplicates: () => new Promise<DuplicateSet[]>((resolve) => (finish = resolve)) });
  await user.click(await screen.findByTitle("Cleanup"));
  expect(await screen.findByText("old.zip")).toBeTruthy();
  await user.click(screen.getByRole("tab", { name: "Duplicates …" }));
  expect(screen.getByText("Comparing files…")).toBeTruthy();
  finish([]);
  expect(await screen.findByText("No duplicates")).toBeTruthy();
});

test("a scan is deleted only after a yes", async () => {
  let isSure = false;
  const user = start({ confirm: () => isSure, delete_scan: () => null });
  await user.click(await screen.findByText("Scans"));
  await user.click(await screen.findByText("Delete"));
  await waitFor(() => expect(asked("confirm")).toHaveLength(1));
  expect(asked("delete_scan")).toEqual([]);
  isSure = true;
  await user.click(screen.getByText("Delete"));
  expect(await screen.findByText("No scans yet.")).toBeTruthy();
  expect(asked("delete_scan")).toEqual([{ scanId: "scan-1" }]);
});

test("how long scans are kept, the log and the theme", async () => {
  const user = start({
    set_keep_scans: ({ keep }) => ({ ...STORAGE, keepScans: keep })
  });
  await user.click(await screen.findByText("Scans"));
  await user.selectOptions(await screen.findByRole("combobox"), "3d");
  expect(asked("set_keep_scans")).toEqual([{ keep: "3d" }]);
  await say({ type: "log", scanId: "scan-1", at: Date.now(), level: "success", message: "finished /home/me" });
  await user.click(screen.getByText("Logs"));
  expect(await screen.findByText("finished /home/me")).toBeTruthy();
  await user.click(screen.getByText("Dark"));
  expect(asked("set_theme")).toEqual([{ theme: "dark" }]);
  expect(document.documentElement.dataset.theme).toBe("dark");
});

test("the hint leads to Ask AI, and stays away once closed", async () => {
  const user = start({ agent_message: () => null, allow_agents: () => "key 123", stop_agents: () => null });
  const hint = (await screen.findByText("Not sure what to delete?")).closest<HTMLElement>(".ask-ai-hint")!;
  await user.click(within(hint).getByText("Ask AI"));
  expect(await screen.findByText("Let AI tell you what to delete")).toBeTruthy();
  expect(screen.getByText(/^AI can make mistakes/)).toBeTruthy();
  expect((screen.getByRole("switch") as HTMLInputElement).checked).toBe(false);
  expect(screen.queryByText("Turn off AI access")).toBeNull();
  expect(asked("allow_agents")).toEqual([]);

  await user.click(screen.getByText("Copy message for AI"));
  expect(await screen.findByText("Copied! Now paste it into your AI app")).toBeTruthy();
  await user.click(screen.getByText("See what gets copied"));
  expect(within(screen.getByRole("dialog")).getByText("key 123")).toBeTruthy();
  await user.click(screen.getByTitle("Close"));
  await user.click(screen.getByText("Turn off AI access"));
  expect(await screen.findByText("Copy message for AI")).toBeTruthy();
  expect(asked("stop_agents")).toHaveLength(1);
  expect(asked("allow_agents")).toEqual([{ copy: true }]);

  // Looking at the text shows a key that works, without copying anything.
  await user.click(screen.getByText("See what gets copied"));
  expect(within(await screen.findByRole("dialog")).getByText("key 123")).toBeTruthy();
  expect(asked("allow_agents")).toEqual([{ copy: true }, { copy: false }]);
  expect(within(screen.getByRole("dialog")).getByText("Copy message for AI")).toBeTruthy();
  await user.click(screen.getByTitle("Close"));
  expect(screen.getByText("Turn off AI access")).toBeTruthy();

  await user.click(screen.getByText("Cleanup"));
  await user.click(await screen.findByTitle("Don't show this again"));
  expect(screen.queryByText("Not sure what to delete?")).toBeNull();
  cleanup();
  start();
  await screen.findAllByText("Movies");
  expect(screen.queryByText("Not sure what to delete?")).toBeNull();
});

test("the hint is there while a scan runs and after it was stopped, not when it failed", async () => {
  const meta = (status: ScanMeta["status"]): ScanMeta => ({ ...SCAN, status });
  start({
    scans: () => [meta("running")],
    folder: ({ path }) => ({ scan: meta("running"), node: node(path, 6 * MB, "directory"), children: TREE[path] ?? [], errors: [] })
  });
  expect(await screen.findByText("Not sure what to delete?")).toBeTruthy();
  await say({ type: "scan-update", scan: meta("cancelled") });
  expect(screen.getByText("Not sure what to delete?")).toBeTruthy();
  await say({ type: "scan-update", scan: meta("failed") });
  expect(screen.queryByText("Not sure what to delete?")).toBeNull();
});

test("letting AI delete is a choice, and changes what gets copied", async () => {
  let may = false;
  const user = start({
    agent_message: () => (may ? "you may delete" : "do not delete"),
    allow_agents: () => "do not delete",
    stop_agents: () => null,
    let_agents_trash: ({ may: next }) => void (may = next)
  });
  await user.click(await screen.findByTitle("Ask AI"));
  const lever = screen.getByRole("switch") as HTMLInputElement;
  await user.click(screen.getByText("Copy message for AI"));
  await screen.findByText("Copied! Now paste it into your AI app");
  await user.click(lever);
  expect(lever.checked).toBe(true);
  expect(asked("let_agents_trash")).toEqual([{ may: true }]);
  expect(screen.getByText("Bytescape asks you first, every time. Files go to Trash.")).toBeTruthy();
  // The one copied before says something else.
  await screen.findByText("Copy message for AI");
  await user.click(screen.getByText("See what gets copied"));
  expect(within(await screen.findByRole("dialog")).getByText("you may delete")).toBeTruthy();
  await user.click(screen.getByTitle("Close"));
  await user.click(screen.getByText("Turn off AI access"));
  expect(lever.checked).toBe(false);
});

test("nothing AI wants to delete goes without a yes", async () => {
  const user = start({ open_item: () => null });
  await screen.findAllByText("Movies");
  const request = (id: string) => ({
    id,
    bytes: 7 * MB,
    items: [
      { path: "/home/me/build", name: "build", kind: "directory" as const, size: 6 * MB },
      { path: "/home/me/old.zip", name: "old.zip", kind: "file" as const, size: MB }
    ]
  });
  await say({ type: "trash-asked", request: request("one") });
  const dialog = within(screen.getByRole("alertdialog"));
  expect(dialog.getByText(/these 2 items/).textContent).toContain("7.00 MB");
  expect(dialog.getByText(/Whole folder/).textContent).toContain("/home/me/build");
  expect(document.activeElement).toBe(dialog.getByText("No, keep them"));
  await user.click(dialog.getByTitle("Show old.zip"));
  expect(asked("open_item")).toEqual([{ path: "/home/me/old.zip", action: "reveal" }]);

  // Not at once: the click may have been for something else. Enter means no.
  const yes = dialog.getByText("Move to Trash") as HTMLButtonElement;
  expect(yes.disabled).toBe(true);
  act(() => dialog.getByText("No, keep them").focus());
  await user.keyboard("{Enter}");
  expect(asked("answer_trash")).toEqual([{ id: "one", yes: false }]);
  await say({ type: "trash-answered", id: "one", job: null });
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(asked("suggestions")).toHaveLength(1);

  await say({ type: "trash-asked", request: request("two") });
  await say({ type: "trash-answered", id: "one", job: null });
  const second = within(screen.getByRole("alertdialog"));
  await waitFor(() => expect((second.getByText("Move to Trash") as HTMLButtonElement).disabled).toBe(false), { timeout: 2000 });
  await user.click(second.getByText("Move to Trash"));
  expect(asked("answer_trash")[1]).toEqual({ id: "two", yes: true });
  expect(second.getByText("Moving…")).toBeTruthy();
  const job: TrashJob = { id: "job", scanId: "scan-1", paths: [], firesAt: 0, status: "committed", error: null, freedBytes: 7 * MB };
  await say({ type: "trash-answered", id: "two", job });
  expect(screen.queryByRole("alertdialog")).toBeNull();
  await waitFor(() => expect(asked("suggestions")).toHaveLength(2));
});

test("Ask AI says why it did not work", async () => {
  const user = start({
    agent_message: () => null,
    allow_agents: () => Promise.reject({ message: "No free port" })
  });
  await user.click(await screen.findByTitle("Ask AI"));
  await user.click(await screen.findByText("Copy message for AI"));
  expect(await screen.findByText("No free port")).toBeTruthy();
  expect(screen.queryByText("Copied! Now paste it into your AI app")).toBeNull();
});

test("Cleanup without a scan says what to do, and does not wait for one", async () => {
  const user = start({ scans: () => [] });
  await screen.findByText("Scan home folder");
  await user.click(screen.getByTitle("Cleanup"));
  expect(await screen.findByText("No scan yet")).toBeTruthy();
  expect(screen.queryByText("Looking for what can go…")).toBeNull();
});

test("while the disks are being asked, a place is kept for them", async () => {
  let answer: (places: StartPlace[]) => void = () => {};
  start({ scans: () => [], start_places: () => new Promise((resolve) => (answer = resolve)) });
  expect(await screen.findByText("Looking for your disks…")).toBeTruthy();
  expect(document.querySelector(".start-place-loading")).toBeTruthy();
  expect((screen.getByText("Scan") as HTMLButtonElement).disabled).toBe(true);
  act(() => answer([disk("D", "", 600 * MB)]));
  expect(await screen.findByText("Scan D:")).toBeTruthy();
  expect(document.querySelector(".start-place-loading")).toBeNull();
});

test("the menu is there before the last scan is open", async () => {
  let answer: (scans: ScanMeta[]) => void = () => {};
  const user = start({ scans: () => new Promise((resolve) => (answer = resolve)) });
  expect(screen.getByRole("status", { name: "Loading" })).toBeTruthy();
  expect(screen.queryByText("What’s eating your disk?")).toBeNull();
  await user.click(screen.getByTitle("Cleanup"));
  expect(screen.queryByText("No scan yet")).toBeNull();
  await user.click(screen.getByTitle("Ask AI"));
  expect(await screen.findByText("Let AI tell you what to delete")).toBeTruthy();
  await user.click(screen.getByTitle("Analyze"));
  act(() => answer([SCAN]));
  expect((await screen.findAllByText("Movies")).length).toBeGreaterThan(0);
  expect(screen.queryByRole("status", { name: "Loading" })).toBeNull();
});

test("it always starts in the simple view", async () => {
  const user = start();
  await user.click(await screen.findByText("Advanced"));
  await waitFor(() => expect(document.querySelector(".treemap")).toBeTruthy());
  cleanup();
  start();
  await screen.findAllByText("Movies");
  expect(document.querySelector(".treemap")).toBeNull();
});

test("folders that macOS protects are named, shown where they are, and lead to the settings", async () => {
  const backups = "/home/me/Library/MobileSync";
  const hiddenNode = { ...node(backups, 0, "directory"), isHidden: true };
  const user = start({
    hidden_folders: () => ({ atLeastBytes: 108 * 1024 * MB, places: [{ name: "iPhone and iPad backups", path: backups }] }),
    folder: ({ path }) => ({
      scan: SCAN,
      node: node(path, 6 * MB, "directory"),
      children: path === "/home/me" ? [{ ...node("/home/me/Library", 5 * MB, "directory"), hiddenCount: 1 }] : [node(`${path}/Caches`, MB, "directory"), hiddenNode],
      errors: []
    }),
    open_item: () => null,
    open_privacy_settings: () => null
  });
  expect(await screen.findByText("At least 108 GB is missing here")).toBeTruthy();
  await user.click(screen.getByText("iPhone and iPad backups"));
  expect(asked("open_item")).toEqual([{ path: backups, action: "reveal" }]);

  // On the way there, and at the place itself: no size, and nothing to send to Trash.
  const inside = await screen.findByText("1 hidden inside");
  expect(screen.getByTitle(/can't go to Trash from here/)).toHaveProperty("disabled", true);
  await user.click(inside);
  const row = (await screen.findByText("Hidden by macOS")).closest("button")!;
  expect(within(row).getByText("MobileSync")).toBeTruthy();
  expect(within(row).getByText("iPhone and iPad backups")).toBeTruthy();
  expect(screen.queryByTitle("Move MobileSync to Trash")).toBeNull();
  await user.click(row);
  expect(asked("open_item")).toHaveLength(2);

  await user.click(screen.getByText("Allow access"));
  expect(asked("open_privacy_settings")).toHaveLength(1);
  expect(screen.getByText("Scan again.")).toBeTruthy();
});

test("missing access is said before the first scan and during it, and is gone once given", async () => {
  let needsAccess = true;
  const title = "Let Bytescape see everything";
  const user = start({ scans: () => [], needs_access: () => needsAccess, start_scan: () => ({ ...SCAN, status: "running" }), open_privacy_settings: () => null });
  expect(await screen.findByText(title)).toBeTruthy();
  await user.click(screen.getByText("Allow access"));
  expect(asked("open_privacy_settings")).toHaveLength(1);
  expect(screen.getByText("Start the scan.")).toBeTruthy();

  await user.click(screen.getByText("Scan home folder"));
  expect(await screen.findByText("Scanning")).toBeTruthy();
  expect(screen.getByText(title)).toBeTruthy();

  needsAccess = false;
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(screen.queryByText(title)).toBeNull());
});

test("a finished scan that misses nothing does not ask for access", async () => {
  start({ needs_access: () => true });
  expect(await screen.findByText("This folder")).toBeTruthy();
  await waitFor(() => expect(asked("hidden_folders")).toHaveLength(1));
  await waitFor(() => expect(screen.queryByText("Let Bytescape see everything")).toBeNull());
});

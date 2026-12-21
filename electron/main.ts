import path from "path";
import { app, BrowserWindow, clipboard, dialog, Menu, nativeImage, nativeTheme, Notification, shell, Tray, type MenuItemConstructorOptions } from "electron";
import { startServer, type ServerHandle } from "../server/index";
import { agentPrompt } from "../server/mcp-tools";

// Fixed so agents can be pointed at a stable MCP URL; falls back to a random
// port when it's taken (e.g. a dev server), and the copied prompt follows.
const PREFERRED_PORT = 5178;

let mainWindow: BrowserWindow | null = null;
let serverHandle: ServerHandle | null = null;
let tray: Tray | null = null;

async function startAppServer(): Promise<ServerHandle> {
  try {
    return await startServer({ host: "127.0.0.1", port: PREFERRED_PORT });
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "EADDRINUSE") throw error;
    return startServer({ host: "127.0.0.1", port: 0 });
  }
}

function mcpUrl(): string | null {
  return serverHandle ? `${serverHandle.url}/mcp` : null;
}

function copyToClipboard(text: string | null, what: string): void {
  if (!text) return;
  clipboard.writeText(text);
  if (Notification.isSupported()) new Notification({ title: "Bytescape", body: `${what} copied to clipboard` }).show();
}

function agentMenuItems(): MenuItemConstructorOptions[] {
  return [
    { label: "Copy Agent Prompt", click: () => copyToClipboard(mcpUrl() && agentPrompt(mcpUrl() as string), "Agent prompt") },
    { label: "Copy MCP Server URL", click: () => copyToClipboard(mcpUrl(), "MCP server URL") }
  ];
}

function installMenus(): void {
  const isMac = process.platform === "darwin";
  const template: MenuItemConstructorOptions[] = [
    ...(isMac ? [{ role: "appMenu" } as MenuItemConstructorOptions] : []),
    { role: "fileMenu" },
    { role: "editMenu" },
    { role: "viewMenu" },
    { label: "Agent", submenu: agentMenuItems() },
    { role: "windowMenu" }
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));

  const icon = nativeImage.createFromPath(path.join(__dirname, "..", "..", "build", "tray.png"));
  tray = new Tray(icon);
  tray.setToolTip("Bytescape");
  tray.setContextMenu(
    Menu.buildFromTemplate([
      { label: "Show Window", click: () => showWindow() },
      { type: "separator" },
      ...agentMenuItems(),
      { type: "separator" },
      { role: "quit" }
    ])
  );
}

function showWindow(): void {
  if (mainWindow && !mainWindow.isDestroyed()) {
    if (mainWindow.isMinimized()) mainWindow.restore();
    mainWindow.show();
    mainWindow.focus();
    return;
  }
  createWindow().catch((error: Error) => dialog.showErrorBox("Startup failed", error.stack || error.message || String(error)));
}

function isWebLink(url: string): boolean {
  try {
    const { protocol } = new URL(url);
    return protocol === "https:" || protocol === "http:";
  } catch {
    return false;
  }
}

function sameOrigin(url: string, base: string): boolean {
  try {
    return new URL(url).origin === new URL(base).origin;
  } catch {
    return false;
  }
}

async function createWindow(): Promise<void> {
  if (!serverHandle) {
    serverHandle = await startAppServer();
  }

  mainWindow = new BrowserWindow({
    width: 1320,
    height: 860,
    minWidth: 1020,
    minHeight: 680,
    title: "Bytescape",
    // The renderer paints a wallpaper behind glass panels; this only shows
    // before the first frame.
    backgroundColor: nativeTheme.shouldUseDarkColors ? "#0f1118" : "#e8ecf6",
    ...(process.platform === "darwin"
      ? { titleBarStyle: "hiddenInset" as const, trafficLightPosition: { x: 18, y: 16 } }
      : {}),
    webPreferences: {
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true
    }
  });

  // Links open in the default browser, and only web links: a file:, smb: or custom
  // scheme URL from page content must never reach the OS.
  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (isWebLink(url)) shell.openExternal(url);
    return { action: "deny" };
  });
  const appUrl = serverHandle.url;
  mainWindow.webContents.on("will-navigate", (event, url) => {
    if (sameOrigin(url, appUrl)) return;
    event.preventDefault();
    if (isWebLink(url)) shell.openExternal(url);
  });

  await mainWindow.loadURL(appUrl);
}

app
  .whenReady()
  .then(async () => {
    await createWindow();
    installMenus();
  })
  .catch((error: Error) => {
    dialog.showErrorBox("Startup failed", error.stack || error.message || String(error));
    app.quit();
  });

app.on("activate", () => {
  if (BrowserWindow.getAllWindows().length === 0) showWindow();
});

// Electron does not wait for an async before-quit handler, so hold the quit
// until the server has closed and, with "keep until quit", the saved scans
// are handed off for deletion (capped so a hang never blocks quitting).
let quitReady = false;
app.on("before-quit", (event) => {
  if (quitReady || !serverHandle) return;
  event.preventDefault();
  const handle = serverHandle;
  serverHandle = null;
  const cleanup = (async () => {
    await handle.cleanupForQuit().catch((error: Error) => console.error(`Scan cleanup on quit failed: ${error.message}`));
    await handle.close().catch(() => {});
  })();
  void Promise.race([cleanup, new Promise((resolve) => setTimeout(resolve, 3000))]).then(() => {
    quitReady = true;
    app.quit();
  });
});

app.on("window-all-closed", () => {
  app.quit();
});

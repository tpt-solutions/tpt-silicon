import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";

// JSON-RPC request/notification/response types
interface JsonRpcRequest {
  jsonrpc: "2.0";
  id: number;
  method: string;
  params?: unknown;
}

interface JsonRpcNotification {
  jsonrpc: "2.0";
  method: string;
  params?: unknown;
}

interface JsonRpcMessage {
  jsonrpc: "2.0";
  id?: number;
  method?: string;
  params?: unknown;
  result?: unknown;
  error?: { code: number; message: string; data?: unknown };
}

// LSP types we use
export interface Diagnostic {
  range: {
    start: { line: number; character: number };
    end: { line: number; character: number };
  };
  severity: 1 | 2 | 3 | 4;
  message: string;
  code?: string | number;
  source?: string;
}

export interface DiagnosticParams {
  uri: string;
  diagnostics: Diagnostic[];
}

// Callbacks for LSP events
export interface LspClientCallbacks {
  onDiagnostics?: (uri: string, diagnostics: Diagnostic[]) => void;
  onPublishDiagnostics?: (params: DiagnosticParams) => void;
}

let nextId = 1;
const pendingRequests = new Map<
  number,
  { resolve: (v: unknown) => void; reject: (e: Error) => void }
>();
let unlistenFn: UnlistenFn | null = null;
let initialized = false;
let callbacks: LspClientCallbacks = {};

function makeRequest(method: string, params?: unknown): Promise<unknown> {
  const id = nextId++;
  const request: JsonRpcRequest = {
    jsonrpc: "2.0",
    id,
    method,
    params,
  };

  return new Promise((resolve, reject) => {
    pendingRequests.set(id, { resolve, reject });
    const json = JSON.stringify(request);
    invoke("lsp_send", { message: `Content-Length: ${json.length}\r\n\r\n${json}` }).catch(
      (err) => {
        pendingRequests.delete(id);
        reject(new Error(`Failed to send LSP request: ${err}`));
      },
    );
  });
}

function sendNotification(method: string, params?: unknown): void {
  const notification: JsonRpcNotification = {
    jsonrpc: "2.0",
    method,
    params,
  };
  const json = JSON.stringify(notification);
  invoke("lsp_send", {
    message: `Content-Length: ${json.length}\r\n\r\n${json}`,
  }).catch(() => {});
}

function parseLspMessage(raw: string): JsonRpcMessage | null {
  // Parse Content-Length framed message
  const headerEnd = raw.indexOf("\r\n\r\n");
  if (headerEnd === -1) return null;

  const body = raw.substring(headerEnd + 4);
  try {
    return JSON.parse(body);
  } catch {
    return null;
  }
}

function handleServerMessage(raw: string): void {
  const msg = parseLspMessage(raw);
  if (!msg) return;

  // Response to a request we sent
  if (msg.id !== undefined && msg.id !== null && (msg.result !== undefined || msg.error !== undefined)) {
    const pending = pendingRequests.get(msg.id);
    if (pending) {
      pendingRequests.delete(msg.id);
      if (msg.error) {
        pending.reject(new Error(msg.error.message));
      } else {
        pending.resolve(msg.result);
      }
    }
    return;
  }

  // Server-initiated notification or request
  if (msg.method) {
    handleServerNotification(msg.method, msg.params);
  }
}

function handleServerNotification(method: string, params: unknown): void {
  switch (method) {
    case "textDocument/publishDiagnostics": {
      const p = params as DiagnosticParams;
      callbacks.onPublishDiagnostics?.(p);
      callbacks.onDiagnostics?.(p.uri, p.diagnostics);
      break;
    }
    // Add more notification handlers as needed
  }
}

/**
 * Initialize the LSP connection. Must be called once before using other methods.
 */
export async function initializeLsp(cb: LspClientCallbacks): Promise<void> {
  if (initialized) return;
  callbacks = cb;

  // Listen for messages from the backend LSP server
  unlistenFn = await listen<string>("lsp-message", (event) => {
    handleServerMessage(event.payload);
  });

  // Send initialize request
  await makeRequest("initialize", {
    processId: null,
    rootUri: null,
    capabilities: {
      textDocument: {
        synchronization: {
          didOpen: true,
          didChange: true,
        },
        completion: {
          completionItem: {
            snippetSupport: false,
          },
        },
      },
    },
  });

  // Send initialized notification
  sendNotification("initialized", {});
  initialized = true;
}

/**
 * Notify the server that a file was opened.
 */
export function didOpen(uri: string, languageId: string, text: string): void {
  sendNotification("textDocument/didOpen", {
    textDocument: {
      uri,
      languageId,
      version: 1,
      text,
    },
  });
}

/**
 * Notify the server that a file's content changed.
 */
export function didChange(uri: string, text: string, version: number): void {
  sendNotification("textDocument/didChange", {
    textDocument: {
      uri,
      version,
    },
    contentChanges: [{ text }],
  });
}

/**
 * Notify the server that a file was saved.
 */
export function didSave(uri: string): void {
  sendNotification("textDocument/didSave", {
    textDocument: { uri },
  });
}

/**
 * Request formatting for a document.
 */
export async function formatting(
  uri: string,
  options?: { tabSize: number; insertSpaces: boolean },
): Promise<{ range: unknown; newText: string }[] | null> {
  try {
    const result = await makeRequest("textDocument/formatting", {
      textDocument: { uri },
      options: options ?? { tabSize: 2, insertSpaces: true },
    });
    return result as { range: unknown; newText: string }[] | null;
  } catch {
    return null;
  }
}

/**
 * Request completion items.
 */
export async function completion(
  uri: string,
  position: { line: number; character: number },
): Promise<unknown[] | null> {
  try {
    const result = await makeRequest("textDocument/completion", {
      textDocument: { uri },
      position,
    });
    if (result && typeof result === "object" && "items" in result) {
      return (result as { items: unknown[] }).items;
    }
    return result as unknown[] | null;
  } catch {
    return null;
  }
}

/**
 * Request hover information.
 */
export async function hover(
  uri: string,
  position: { line: number; character: number },
): Promise<{ contents: { kind: string; value: string } } | null> {
  try {
    const result = await makeRequest("textDocument/hover", {
      textDocument: { uri },
      position,
    });
    return result as { contents: { kind: string; value: string } } | null;
  } catch {
    return null;
  }
}

/**
 * Shut down the LSP server and clean up.
 */
export async function shutdownLsp(): Promise<void> {
  try {
    await makeRequest("shutdown");
    sendNotification("exit");
  } catch {
    // Server may already be gone
  }
  if (unlistenFn) {
    unlistenFn();
    unlistenFn = null;
  }
  pendingRequests.clear();
  initialized = false;
}

/**
 * Convert an LSP DiagnosticSeverity to a Monaco MarkerSeverity.
 */
export function lspSeverityToMonaco(
  severity: 1 | 2 | 3 | 4,
): 1 | 2 | 4 | 8 | 16 {
  switch (severity) {
    case 1:
      return 8; // Error
    case 2:
      return 4; // Warning
    case 3:
      return 2; // Info
    case 4:
      return 1; // Hint
    default:
      return 8;
  }
}

import { isNativeBridgeUnavailableError } from "./nativeBridge";
import type { MessageKey } from "./translations";

/** One explanation per `ErrorCode` in src-tauri/src/error.rs. Each says what happened and what to do next. */
export const ERROR_MESSAGES = {
  alreadyRunning: "error.alreadyRunning",
  appMissing: "error.appMissing",
  bundleInvalid: "error.bundleInvalid",
  bundleMissing: "error.bundleMissing",
  helperFailed: "error.helperFailed",
  internal: "error.unknown",
  invalidAppName: "validation.appName",
  invalidAppPath: "validation.appPath",
  invalidBypass: "validation.bypass",
  invalidHost: "validation.profileHost",
  invalidPort: "validation.profilePort",
  invalidProfileName: "validation.profileName",
  lastProfile: "error.lastProfile",
  launchRefused: "error.launchRefused",
  launchTimeout: "error.launchTimeout",
  linkNotOpened: "error.linkNotOpened",
  migrationFailed: "error.migrationFailed",
  pathUnsupported: "error.pathUnsupported",
  platformUnsupported: "error.platformUnsupported",
  profileInUse: "error.profileInUse",
  profileMissing: "error.profileMissing",
  proxyHostUnresolved: "error.proxyHostUnresolved",
  proxyUnreachable: "error.proxyUnreachable",
  settingsDamaged: "error.settingsDamaged",
  settingsHealthy: "error.settingsHealthy",
  settingsNotBackedUp: "error.settingsNotBackedUp",
  settingsNotSaved: "error.settingsNotSaved",
  settingsUnreadable: "error.settingsUnreadable",
  settingsUnsupported: "error.settingsUnsupported",
} as const satisfies Record<string, MessageKey>;

const messages = new Map<string, MessageKey>(Object.entries(ERROR_MESSAGES));

export interface ErrorDescription {
  message: string;
  /** Untranslated text from the system, a parser or a plugin; useful in a bug report. */
  detail: string | null;
  /** The file or folder that the user may have to look at. */
  path: string | null;
}

export function describeError(error: unknown, t: (key: MessageKey) => string): ErrorDescription {
  if (isNativeBridgeUnavailableError(error)) return { message: t("status.runtimeHint"), detail: null, path: null };
  if (typeof error === "object" && error !== null && "code" in error) {
    const key = messages.get(String(error.code));
    const { detail, path } = error as { detail?: unknown; path?: unknown };
    if (key) return { message: t(key), detail: typeof detail === "string" ? detail : null, path: typeof path === "string" ? path : null };
  }
  const detail = error instanceof Error ? error.message : typeof error === "string" ? error : JSON.stringify(error);
  return { message: t("error.unknown"), detail: detail ?? null, path: null };
}

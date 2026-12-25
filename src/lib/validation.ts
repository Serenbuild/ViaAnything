import type { AppEntry, ProxyProfile } from "./models";
import type { MessageKey } from "./translations";

const MAX_NAME = 70;
/** Counts characters like Rust's `chars()`; `length` would count an emoji twice. */
const validName = (name: string) => { const size = [...name.trim()].length; return size > 0 && size <= MAX_NAME; };

const HOST_LABEL = /^[a-z0-9_](?:[a-z0-9_-]{0,61}[a-z0-9_])?$/i;
const IPV4 = /^(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(?:\.(?!$)|$)){4}$/;

function isIPv6(address: string): boolean {
  if (!/^[0-9a-f:.]+$/i.test(address)) return false;
  try { return new URL(`http://[${address}]/`).hostname !== ""; } catch { return false; }
}

/** An IPv4/IPv6 address or a host name, never with a port. Mirrors `valid_host` in model.rs, which stays authoritative. */
export function isValidHost(value: string): boolean {
  const host = value.trim();
  if (host.startsWith("[") && host.endsWith("]")) return isIPv6(host.slice(1, -1));
  if (host.includes(":")) return isIPv6(host);
  const labels = host.replace(/\.$/, "").split(".");
  if (host.length > 253 || !labels.every((label) => HOST_LABEL.test(label))) return false;
  // A name that ends in a number can only be an IPv4 address, or a typo of one.
  return !/^\d+$/.test(labels[labels.length - 1]) || IPV4.test(host);
}

/** The list behind the text of the bypass field. */
export function parseBypass(text: string): string[] {
  return text.split(",").map((item) => item.trim()).filter(Boolean);
}

/** Returns the key of the message to show, or null when the profile is valid. */
export function validateProfile(profile: ProxyProfile): MessageKey | null {
  if (!validName(profile.name)) return "validation.profileName";
  if (!isValidHost(profile.host)) return "validation.profileHost";
  if (!Number.isInteger(profile.port) || profile.port < 1 || profile.port > 65535) return "validation.profilePort";
  if (profile.bypass.some((item) => !item.trim() || /[,;\s]/.test(item))) return "validation.bypass";
  return null;
}

export function validateApp(entry: AppEntry): MessageKey | null {
  if (!validName(entry.name)) return "validation.appName";
  if (!entry.appPath.startsWith("/") || !entry.appPath.endsWith(".app")) return "validation.appPath";
  if (!entry.profileId) return "validation.appProfile";
  return null;
}

export function appDisplayName(path: string): string {
  return path.split("/").pop()?.replace(/\.app$/, "") ?? "Untitled app";
}

export function displayEndpoint(profile: ProxyProfile): string {
  const host = profile.host.includes(":") && !profile.host.startsWith("[") ? `[${profile.host}]` : profile.host;
  return `${host}:${profile.port}`;
}

import type { AppEntry, ProxyProfile } from "./models";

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

export function validateProfile(profile: ProxyProfile): string | null {
  if (!validName(profile.name)) return "Enter a profile name (up to 70 characters).";
  if (!isValidHost(profile.host)) return "Enter a hostname or IP without a protocol or port.";
  if (!Number.isInteger(profile.port) || profile.port < 1 || profile.port > 65535) return "Port must be between 1 and 65535.";
  if (profile.bypass.some((item) => !item.trim() || /[,;\s]/.test(item))) return "Bypass hosts cannot contain whitespace, commas or semicolons.";
  return null;
}

export function validateApp(entry: AppEntry): string | null {
  if (!validName(entry.name)) return "Enter an application name (up to 70 characters).";
  if (!entry.appPath.startsWith("/") || !entry.appPath.endsWith(".app")) return "Choose a macOS .app bundle.";
  if (!entry.profileId) return "Choose a proxy profile.";
  return null;
}

export function appDisplayName(path: string): string {
  return path.split("/").pop()?.replace(/\.app$/, "") ?? "Untitled app";
}

export function displayEndpoint(profile: ProxyProfile): string {
  const host = profile.host.includes(":") && !profile.host.startsWith("[") ? `[${profile.host}]` : profile.host;
  return `${host}:${profile.port}`;
}

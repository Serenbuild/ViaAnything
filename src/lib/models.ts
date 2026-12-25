export type ProxyScheme = "http" | "socks5";
export type LaunchMode = "environment" | "chromium" | "combined";

export interface ProxyProfile {
  id: string;
  name: string;
  scheme: ProxyScheme;
  host: string;
  port: number;
  bypass: string[];
}

export interface AppEntry {
  id: string;
  name: string;
  appPath: string;
  profileId: string;
  mode: LaunchMode;
}

export interface AppState {
  schemaVersion: number;
  profiles: ProxyProfile[];
  apps: AppEntry[];
}

export interface ResetResult { state: AppState; backup: string | null }

export interface ProxyCheck {
  reachable: boolean;
  latencyMs: number | null;
}

export interface LaunchResult { pid: number }

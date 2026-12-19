import type { RemoteCatalog } from "../types";

export const DEFAULT_CORE_VERSION = "Build 3";

export function getCoreVersion(catalog?: RemoteCatalog | null): string {
  const version = catalog?.latest?.core?.version?.trim();
  return version ? version : DEFAULT_CORE_VERSION;
}

export function formatCoreBadge(catalog?: RemoteCatalog | null): string {
  return `Public Alpha · ${getCoreVersion(catalog)}`;
}

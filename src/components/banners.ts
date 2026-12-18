import { iconSvg, type IconName } from "../icons";
import type { BannerItem } from "../types";
import { esc } from "../utils/html";

export const DISMISSED_BANNERS_KEY = "al_dismissed_banners_v1";

export function getDismissedBannerIds(): string[] {
  try {
    const raw = window.localStorage.getItem(DISMISSED_BANNERS_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((item): item is string => typeof item === "string" && item.length > 0);
  } catch {
    return [];
  }
}

export function hasDismissedBanners(): boolean {
  return getDismissedBannerIds().length > 0;
}

export function dismissBanner(id: string): void {
  const cleanId = id.trim();
  if (!cleanId) return;
  const current = new Set(getDismissedBannerIds());
  current.add(cleanId);
  try {
    window.localStorage.setItem(DISMISSED_BANNERS_KEY, JSON.stringify([...current]));
  } catch {
    // Ignore storage quota or private-mode errors safely.
  }
}

export function resetDismissedBanners(): void {
  try {
    window.localStorage.removeItem(DISMISSED_BANNERS_KEY);
  } catch {
    // Ignore storage errors safely.
  }
}

function bannerIcon(severity: BannerItem["severity"]): IconName {
  if (severity === "success") return "check";
  if (severity === "warning") return "alert";
  return "info";
}

function safeHttpsUrl(raw: string | null): string | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (!trimmed.startsWith("https://")) return null;
  return trimmed;
}

export function renderBanners(banners: BannerItem[]): string {
  const dismissed = new Set(getDismissedBannerIds());
  const visible = banners.filter((b) => b.enabled && !dismissed.has(b.id)).slice(0, 3);
  if (visible.length === 0) return "";

  return `
    <div class="banner-stack" aria-label="Announcements">
      ${visible
        .map((banner) => {
          const severity =
            banner.severity === "success" || banner.severity === "warning"
              ? banner.severity
              : "info";
          const role = severity === "warning" ? "alert" : "status";
          const ctaUrl = safeHttpsUrl(banner.ctaUrl);
          const ctaHtml =
            ctaUrl && banner.ctaLabel
              ? `<a
                  class="button-link btn-sm remote-banner__cta"
                  href="${esc(ctaUrl)}"
                  data-external-link="${esc(ctaUrl)}"
                >
                  <span>${esc(banner.ctaLabel)}</span>
                  ${iconSvg("external")}
                </a>`
              : "";
          const dismissHtml = banner.dismissible
            ? `<button
                type="button"
                class="remote-banner__dismiss"
                data-dismiss-banner="${esc(banner.id)}"
                aria-label="Dismiss announcement"
                title="Dismiss"
              >${iconSvg("close")}</button>`
            : "";

          return `
            <div class="remote-banner remote-banner--${severity}" role="${role}">
              <span class="remote-banner__icon">${iconSvg(bannerIcon(severity))}</span>
              <div class="remote-banner__copy">
                <b class="remote-banner__title">${esc(banner.title)}</b>
                ${banner.message ? `<p class="remote-banner__message">${esc(banner.message)}</p>` : ""}
              </div>
              <div class="remote-banner__actions">
                ${ctaHtml}
                ${dismissHtml}
              </div>
            </div>
          `;
        })
        .join("")}
    </div>
  `;
}

export function bindBannerEvents(root: HTMLElement, onDismiss: () => void): void {
  root.querySelectorAll<HTMLButtonElement>("[data-dismiss-banner]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.dismissBanner;
      if (!id) return;
      dismissBanner(id);
      onDismiss();
    });
  });
}

export const ANOTHERLAYER_LOGO_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="32" height="32" fill="none" aria-hidden="true">
  <defs>
    <filter id="al-stack-shadow" x="-12%" y="-12%" width="124%" height="130%">
      <feDropShadow dx="0" dy="10" stdDeviation="10" flood-color="#0F172A" flood-opacity="0.22" />
    </filter>
    <filter id="al-layer-shadow" x="-10%" y="-10%" width="120%" height="128%">
      <feDropShadow dx="0" dy="7" stdDeviation="6" flood-color="#0B1324" flood-opacity="0.24" />
    </filter>
    <linearGradient id="al-cobalt-top" x1="60" y1="240" x2="452" y2="436" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#3B82F6" />
      <stop offset="45%" stop-color="#2563EB" />
      <stop offset="100%" stop-color="#2563EB" />
    </linearGradient>
    <linearGradient id="al-cobalt-edge" x1="49.92" y1="336" x2="462.08" y2="336" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#2563EB" />
      <stop offset="49%" stop-color="#1D4ED8" />
      <stop offset="100%" stop-color="#1E40AF" />
    </linearGradient>
    <linearGradient id="al-cyan-top" x1="60" y1="148" x2="452" y2="344" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#38BDF8" />
      <stop offset="45%" stop-color="#0EA5E9" />
      <stop offset="100%" stop-color="#0EA5E9" />
    </linearGradient>
    <linearGradient id="al-cyan-edge" x1="49.92" y1="244" x2="462.08" y2="244" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#0EA5E9" />
      <stop offset="49%" stop-color="#0284C7" />
      <stop offset="100%" stop-color="#0369A1" />
    </linearGradient>
    <linearGradient id="al-emerald-top" x1="60" y1="56" x2="452" y2="252" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#34D399" />
      <stop offset="45%" stop-color="#10B981" />
      <stop offset="100%" stop-color="#10B981" />
    </linearGradient>
    <linearGradient id="al-emerald-edge" x1="49.92" y1="152" x2="462.08" y2="152" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#10B981" />
      <stop offset="49%" stop-color="#059669" />
      <stop offset="100%" stop-color="#047857" />
    </linearGradient>
  </defs>
  <g filter="url(#al-stack-shadow)">
    <path d="M 49.92 335 Q 49.92 343 67.84 351 L 220.16 419 Q 256 435 291.84 419 L 444.16 351 Q 462.08 343 462.08 335 L 462.08 364 Q 462.08 372 444.16 380 L 291.84 448 Q 256 464 220.16 448 L 67.84 380 Q 49.92 372 49.92 364 Z" fill="url(#al-cobalt-edge)" />
    <path d="M 220.16 252 Q 256 236 291.84 252 L 444.16 320 Q 480 336 444.16 352 L 291.84 420 Q 256 436 220.16 420 L 67.84 352 Q 32 336 67.84 320 Z" fill="url(#al-cobalt-top)" />
    <path d="M 220.16 253 Q 256 237 291.84 253 L 444.16 321 Q 478 336 444.16 351 L 291.84 419 Q 256 435 220.16 419 L 67.84 351 Q 34 336 67.84 321 Z" stroke="#FFFFFF" stroke-opacity="0.22" stroke-width="2" />
  </g>
  <g filter="url(#al-layer-shadow)">
    <path d="M 49.92 243 Q 49.92 251 67.84 259 L 220.16 327 Q 256 343 291.84 327 L 444.16 259 Q 462.08 251 462.08 243 L 462.08 272 Q 462.08 280 444.16 288 L 291.84 356 Q 256 372 220.16 356 L 67.84 288 Q 49.92 280 49.92 272 Z" fill="url(#al-cyan-edge)" />
    <path d="M 220.16 160 Q 256 144 291.84 160 L 444.16 228 Q 480 244 444.16 260 L 291.84 328 Q 256 344 220.16 328 L 67.84 260 Q 32 244 67.84 228 Z" fill="url(#al-cyan-top)" />
    <path d="M 220.16 161 Q 256 145 291.84 161 L 444.16 229 Q 478 244 444.16 259 L 291.84 327 Q 256 343 220.16 327 L 67.84 259 Q 34 244 67.84 229 Z" stroke="#FFFFFF" stroke-opacity="0.28" stroke-width="2" />
  </g>
  <g filter="url(#al-layer-shadow)">
    <path d="M 49.92 151 Q 49.92 159 67.84 167 L 220.16 235 Q 256 251 291.84 235 L 444.16 167 Q 462.08 159 462.08 151 L 462.08 180 Q 462.08 188 444.16 196 L 291.84 264 Q 256 280 220.16 264 L 67.84 196 Q 49.92 188 49.92 180 Z" fill="url(#al-emerald-edge)" />
    <path d="M 220.16 68 Q 256 52 291.84 68 L 444.16 136 Q 480 152 444.16 168 L 291.84 236 Q 256 252 220.16 236 L 67.84 168 Q 32 152 67.84 136 Z" fill="url(#al-emerald-top)" />
    <path d="M 220.16 69 Q 256 53 291.84 69 L 444.16 137 Q 478 152 444.16 167 L 291.84 235 Q 256 251 220.16 235 L 67.84 167 Q 34 152 67.84 137 Z" stroke="#FFFFFF" stroke-opacity="0.32" stroke-width="2" />
  </g>
</svg>`;

const ICON_PATHS = {
  tests: "M3 12h5l3-9 4 18 2-9h4",
  run: "M5 4v16l15-8z",
  plugins: "M3 3h7a3 3 0 1 1 5 0h6v7a3 3 0 1 0 0 5v6h-7a3 3 0 1 0-5 0H3v-6a3 3 0 1 0 0-5z",
  reports: "M5 2h10l4 4v16H5z M9 11h6m-6 4h6M14 2v5h5",
  settings: "M3 6h4m4 0h10M3 18h10m4 0h4M7 4h4v4H7zM13 16h4v4h-4z",
  dark: "M21 13A9 9 0 1 1 11 3a8 8 0 0 0 10 10Z",
  light:
    "M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0M12 1v2m0 18v2M1 12h2m18 0h2M4 4l2 2m12 12 2 2M4 20l2-2M18 6l2-2",
  check: "M4 12l5 5L20 6",
  alert: "M12 9v4m0 4h.01M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z",
  folder: "M2 5h8l2 2h10v13H2z",
  copy: "M9 9h12v12H9zM15 6V3H3v12h3",
  chip: "M5 5h14v14H5zM9 9h6v6H9zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
  cube: "M12 2l10 5v10l-10 5-10-5V7zM2 7l10 5 10-5M12 12v10",
  shield: "M12 3l7 3v5c0 4.5-3 8.2-7 10-4-1.8-7-5.5-7-10V6l7-3z",
  external: "M14 3h7v7m0-7L10 14m-4-7H4a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-2",
  info: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 16v-4m0-4h.01",
  close: "M18 6L6 18M6 6l12 12",
  refresh: "M21 12a9 9 0 1 1-2.64-6.36L21 8m0-5v5h-5",
  archive: "M3 4h18v4H3zM5 8v12h14V8M10 12h4",
} as const;

export type IconName = keyof typeof ICON_PATHS;

export function iconSvg(name: IconName, className = "icon"): string {
  return `<svg class="${className}" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="${ICON_PATHS[name]}"/></svg>`;
}

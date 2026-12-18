import type { ModalConfig } from "../types";
import { esc } from "../utils/html";

let activeConfig: ModalConfig | null = null;

export function openModal(config: ModalConfig): void {
  activeConfig = config;
  const dialog = document.getElementById("al-modal") as HTMLDialogElement | null;
  if (!dialog) return;

  const titleEl = dialog.querySelector("[data-modal-title]") as HTMLElement;
  const bodyEl = dialog.querySelector("[data-modal-body]") as HTMLElement;
  const confirmBtn = dialog.querySelector("[data-modal-confirm]") as HTMLButtonElement;
  const secondaryBtn = dialog.querySelector("[data-modal-secondary]") as HTMLButtonElement;
  const closeBtn = dialog.querySelector("[data-modal-close]") as HTMLButtonElement;

  titleEl.textContent = config.title;
  bodyEl.textContent = config.body;

  if (config.confirmLabel) {
    confirmBtn.hidden = false;
    confirmBtn.textContent = config.confirmLabel;
  } else {
    confirmBtn.hidden = true;
  }

  if (config.secondaryLabel) {
    secondaryBtn.hidden = false;
    secondaryBtn.textContent = config.secondaryLabel;
  } else {
    secondaryBtn.hidden = true;
  }

  closeBtn.textContent = config.confirmLabel ? "Cancel" : "Close";
  if (!dialog.open) {
    dialog.showModal();
  }
}

export function renderModalShell(): string {
  return `
    <dialog id="al-modal" class="modal-box" aria-labelledby="al-modal-heading">
      <h2 id="al-modal-heading" data-modal-title></h2>
      <p data-modal-body></p>
      <div class="flex" style="justify-content: flex-end;">
        <button type="button" data-modal-close>Close</button>
        <button type="button" data-modal-secondary hidden></button>
        <button type="button" class="btn-primary" data-modal-confirm hidden></button>
      </div>
    </dialog>
  `;
}

export function bindModalEvents(): void {
  const dialog = document.getElementById("al-modal") as HTMLDialogElement | null;
  if (!dialog) return;

  const closeBtn = dialog.querySelector("[data-modal-close]") as HTMLButtonElement;
  const confirmBtn = dialog.querySelector("[data-modal-confirm]") as HTMLButtonElement;
  const secondaryBtn = dialog.querySelector("[data-modal-secondary]") as HTMLButtonElement;

  closeBtn.addEventListener("click", () => dialog.close());
  confirmBtn.addEventListener("click", async () => {
    const fn = activeConfig?.onConfirm;
    dialog.close();
    if (fn) await fn();
  });
  secondaryBtn.addEventListener("click", async () => {
    const fn = activeConfig?.onSecondary;
    dialog.close();
    if (fn) await fn();
  });
}

export function formatModalSummary(lines: string[]): string {
  return esc(lines.join("\n"));
}

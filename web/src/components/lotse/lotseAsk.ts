export const LOTSE_ASK_EVENT = "klar-lotse-ask";
export const LOTSE_PENDING_PROMPT_KEY = "klar-lotse-pending-prompt";

export function askLotse(prompt: string): void {
  const trimmed = prompt.trim();
  if (!trimmed) return;
  try {
    window.sessionStorage.setItem(LOTSE_PENDING_PROMPT_KEY, trimmed);
  } catch {
    /* ignore */
  }
  window.dispatchEvent(new CustomEvent(LOTSE_ASK_EVENT, { detail: { prompt: trimmed } }));
}

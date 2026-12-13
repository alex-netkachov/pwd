// Copying secrets: the value is cleared from the clipboard after 10
// seconds, unless something else was copied since.
//
// Browsers allow clipboard access only while the page has the focus, and
// after 10 seconds the user is usually pasting into another window. A
// clear that is refused is kept and tried again whenever the page gets the
// focus back.

const CLEAR_AFTER_MS = 10_000;

/** The secret still to clear, when the browser refused to clear it. */
let pending: string | null = null;

async function clearIfOurs(value: string): Promise<boolean> {
  try {
    // reading needs permission; without it, clear anyway rather than
    // leave a password on the clipboard
    const current = await navigator.clipboard.readText().catch(() => value);
    if (current === value) await navigator.clipboard.writeText('');
    return true;
  } catch {
    return false; // the page does not have the focus
  }
}

async function retry(): Promise<void> {
  if (pending !== null && document.hasFocus() && (await clearIfOurs(pending))) {
    pending = null;
  }
}

window.addEventListener('focus', () => void retry());
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') void retry();
});

export async function copySecret(value: string, name: string): Promise<string> {
  try {
    await navigator.clipboard.writeText(value);
  } catch {
    return 'The browser did not allow copying.';
  }
  pending = null;
  setTimeout(async () => {
    if (!(await clearIfOurs(value))) pending = value;
  }, CLEAR_AFTER_MS);
  return `Copied ${name}; cleared after 10 seconds, or when you come back to this page.`;
}

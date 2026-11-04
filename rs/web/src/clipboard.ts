// Copying secrets: the value is cleared from the clipboard after 10
// seconds, unless something else was copied since.

const CLEAR_AFTER_MS = 10_000;

export async function copySecret(value: string, name: string): Promise<string> {
  try {
    await navigator.clipboard.writeText(value);
  } catch {
    return 'The browser did not allow copying.';
  }
  setTimeout(async () => {
    try {
      // reading needs permission; without it, clear anyway rather than
      // leave a password on the clipboard
      const current = await navigator.clipboard.readText().catch(() => value);
      if (current === value) await navigator.clipboard.writeText('');
    } catch {
      // the page lost focus; the browser refuses clipboard access
    }
  }, CLEAR_AFTER_MS);
  return `Copied ${name}; the clipboard is cleared in 10 seconds.`;
}

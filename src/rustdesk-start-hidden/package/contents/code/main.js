// RustDesk 1.5.5 always shows its main window at start, and closing it quits
// hosting, so this minimizes the main window of a freshly started RustDesk and
// keeps it off the taskbar, Alt+Tab and the pager until it is opened again.
// RustDesk only shows its main window again while another of its windows is
// open, so one that maps with no other open belongs to a new process.
// RustDesk undoes the minimize right after it maps, so it is redone for a few
// seconds, and KWin resets an X11 window's skipTaskbar on every visibility
// change (X11Window::updateVisibility), so that is set again too.

const settleMs = 5000;

function isRustDesk(window) {
  return window.resourceClass === "Rustdesk" && window.normalWindow;
}

function hideFreshRustDesk(window) {
  if (!isRustDesk(window)) return;
  if (workspace.windowList().some(other => other !== window && isRustDesk(other))) return;
  const addedAt = Date.now();
  let hidden = true;
  const keepOffTaskbar = () => {
    if (hidden && !window.skipTaskbar) window.skipTaskbar = true;
  };
  const onMinimizedChanged = () => {
    if (window.minimized) return;
    if (Date.now() - addedAt < settleMs) {
      window.minimized = true;
      return;
    }
    hidden = false;
    window.skipTaskbarChanged.disconnect(keepOffTaskbar);
    window.minimizedChanged.disconnect(onMinimizedChanged);
    window.skipTaskbar = false;
    window.skipSwitcher = false;
    window.skipPager = false;
  };
  window.skipTaskbarChanged.connect(keepOffTaskbar);
  window.minimizedChanged.connect(onMinimizedChanged);
  window.skipSwitcher = true;
  window.skipPager = true;
  window.minimized = true;
  keepOffTaskbar();
}

workspace.windowAdded.connect(hideFreshRustDesk);

// Plasma shows every notification popup on the screen of one panel, also over a
// fullscreen window there, and has no setting for the screen. This moves the
// popups to another screen, the nearest on the left first, for as long as theirs
// shows a fullscreen window.
// Plasma keeps setting the position it wants, so that one is remembered and the
// popup's place is worked out again from it after every change.

const edgeDistance = 36; // Plasma's own gap between a popup and the screen's edge
const overlayLayer = 9; // KWin's OverlayLayer, the one above critical notifications

const popups = []; // home is where Plasma put it, goals are the places it got here since

function belongsTo(window, parent) {
  for (let w = window; w; w = w.transientFor) {
    if (w === parent) return true;
  }
  return false;
}

function isOnDesktop(window, output) {
  return window.onAllDesktops || window.desktops.includes(workspace.currentDesktopForScreen(output));
}

function showsFullscreen(output) {
  const active = workspace.activeWindow;
  const behind = window => active && active.normalWindow && active.output === output && !belongsTo(active, window);
  return workspace.stackingOrder.some(window => window.fullScreen && !window.deleted && !window.minimized
    && window.output === output && isOnDesktop(window, output) && !behind(window));
}

// An overlay over a whole screen, such as one that blacks it out, would hide the popup.
function isCovered(output) {
  const screen = output.geometry;
  return workspace.stackingOrder.some(window => {
    const area = window.frameGeometry;
    return window.layer === overlayLayer && !window.deleted && area.left <= screen.left && area.top <= screen.top
      && area.right >= screen.right && area.bottom >= screen.bottom;
  });
}

function spareScreen(from) {
  const offset = output => output.geometry.left - from.geometry.left;
  return workspace.screens
    .filter(output => output !== from && !showsFullscreen(output) && !isCovered(output))
    .sort((a, b) => (offset(a) >= 0) - (offset(b) >= 0) || Math.abs(offset(a)) - Math.abs(offset(b)))[0];
}

function workArea(output) {
  return workspace.clientArea(KWin.PlacementArea, output, workspace.currentDesktopForScreen(output));
}

// Plasma stacks its popups from the top or the bottom edge, whichever one of them is closest to.
function isStackLow(area) {
  const above = Math.min(...popups.map(({ home }) => home.y - area.top));
  const below = Math.min(...popups.map(({ home, window }) => area.bottom - home.y - window.height));
  return below < above;
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function placeOn(to, from, { home, window }) {
  const source = workArea(from);
  const target = workArea(to);
  const y = isStackLow(source) ? target.bottom - (source.bottom - home.y) : target.top + (home.y - source.top);
  const isLeft = to.geometry.left < from.geometry.left;
  return {
    x: isLeft ? target.right - edgeDistance - window.width : target.left + edgeDistance,
    y: clamp(y, target.top, target.bottom - window.height),
  };
}

function screenOf({ home, window }) {
  const x = home.x + window.width / 2;
  const y = home.y + window.height / 2;
  return workspace.screens.find(({ geometry }) => x >= geometry.left && x < geometry.right
    && y >= geometry.top && y < geometry.bottom);
}

// Plasma does not always place a popup again when a screen is turned off.
function backOnScreen(window) {
  const area = workArea(workspace.screenAt({ x: window.x, y: window.y }));
  return {
    x: clamp(window.x, area.left, area.right - window.width),
    y: clamp(window.y, area.top, area.bottom - edgeDistance - window.height),
  };
}

// KWin rounds positions on a scaled screen.
function isNear(a, b) {
  return Math.abs(a.x - b.x) <= 1 && Math.abs(a.y - b.y) <= 1;
}

function place(popup) {
  const { window } = popup;
  if (!screenOf(popup)) popup.home = backOnScreen(window);
  const from = screenOf(popup);
  const to = showsFullscreen(from) ? spareScreen(from) : null;
  const goal = to ? placeOn(to, from, popup) : popup.home;
  if (isNear(window, goal)) return;
  popup.isMoving = true;
  window.frameGeometry = { x: goal.x, y: goal.y, width: window.width, height: window.height };
  // The size above would stay fixed, and the empty one lets Plasma choose it again.
  window.frameGeometry = { x: goal.x, y: goal.y, width: 0, height: 0 };
  popup.isMoving = false;
  popup.goals.push({ x: window.x, y: window.y });
}

function placeAll() {
  popups.forEach(place);
}

function follow(window) {
  const popup = { window, home: { x: window.x, y: window.y }, goals: [], isMoving: false };
  window.frameGeometryChanged.connect(() => {
    if (popup.isMoving) return;
    if (!popup.goals.some(goal => isNear(window, goal))) {
      popup.home = { x: window.x, y: window.y };
      popup.goals = [];
    }
    placeAll();
  });
  popups.push(popup);
}

function watch(window) {
  if (window.resourceName === "plasmashell" && (window.notification || window.criticalNotification)) follow(window);
  if (!window.normalWindow) return;
  window.fullScreenChanged.connect(placeAll);
  window.minimizedChanged.connect(placeAll);
  window.outputChanged.connect(placeAll);
}

workspace.stackingOrder.forEach(watch);
placeAll();
workspace.windowAdded.connect(window => {
  watch(window);
  placeAll();
});
workspace.windowRemoved.connect(window => {
  const index = popups.findIndex(popup => popup.window === window);
  if (index >= 0) popups.splice(index, 1);
  placeAll();
});
workspace.windowActivated.connect(placeAll);
workspace.currentDesktopChanged.connect(placeAll);
workspace.screensChanged.connect(placeAll);
workspace.virtualScreenGeometryChanged.connect(placeAll);

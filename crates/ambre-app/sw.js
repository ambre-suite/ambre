// The one service worker of Ambre: a documented exception to the Rust-first
// pillar (README.md, "Bootstrap shims"; ARCH-011, ARCH-145, ARCH-146).
//
// A Web Push wakes it with an empty payload. It raises one notification that
// names nothing, and a click focuses an open tab or opens one. It holds no
// key, reads no data, loads no wasm and handles no fetch: the client runs in
// each tab, never here. `scripts/crate_boundaries.py` holds these bans.

const TITLE = {
  en: ["Ambre", "New activity"],
  fr: ["Ambre", "Nouvelle activité"],
};

function words() {
  const tag = (self.navigator.language || "en").slice(0, 2).toLowerCase();
  return TITLE[tag] || TITLE.en;
}

self.addEventListener("push", (event) => {
  const [title, body] = words();
  event.waitUntil(
    self.registration.showNotification(title, { body, tag: "ambre", renotify: false }),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((tabs) => {
      const open = tabs.find((tab) => "focus" in tab);
      return open ? open.focus() : self.clients.openWindow("/");
    }),
  );
});

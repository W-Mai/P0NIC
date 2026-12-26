// Offline PWA Service Worker for P0NIC (version-stamped by tools/build_web.sh).
const BUILD_VER = "__P0NIC_BUILD__";
const CACHE_NAME = `p0nic-${BUILD_VER}`;
// Pre-cache only lightweight shell/icon assets during `install`.
// `p0nic.js` and `p0nic_bg.wasm` are fetched once by the page and cached on
// first response in `fetch` below, avoiding duplicate WASM downloads on deploy.
const CORE_ASSETS = [
  "./",
  "./index.html",
  "./favicon.svg",
  "./icon-192.png",
  "./icon-512.png",
  "./apple-touch-icon.png",
  "./site.webmanifest",
];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => cache.addAll(CORE_ASSETS))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key.startsWith("p0nic-") && key !== CACHE_NAME)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Network-first for HTML navigations so fresh deployments activate right away
  // while falling back seamlessly to the cached offline shell with no network.
  if (req.mode === "navigate") {
    event.respondWith(
      fetch(req)
        .then((resp) => {
          if (resp.ok) {
            const copy = resp.clone();
            caches.open(CACHE_NAME).then((c) => c.put("./index.html", copy));
          }
          return resp;
        })
        .catch(() => caches.match("./index.html")),
    );
    return;
  }

  // Never permanently store `&t=` / `&_r=` cache-busting retry URLs under unique
  // zombie keys. Fetch fresh from the network and, if it matches the active
  // BUILD_VER, normalize into the clean `?v=${BUILD_VER}` cache key.
  if (url.searchParams.has("t") || url.searchParams.has("_r")) {
    event.respondWith(
      fetch(req).then((resp) => {
        if (
          resp.ok &&
          resp.type === "basic" &&
          url.searchParams.get("v") === BUILD_VER
        ) {
          const cleanUrl = new URL(url.href);
          cleanUrl.searchParams.delete("t");
          cleanUrl.searchParams.delete("_r");
          const copy = resp.clone();
          caches.open(CACHE_NAME).then((c) => c.put(cleanUrl.href, copy));
        }
        return resp;
      }),
    );
    return;
  }

  // Cache-first for version-stamped JS/WASM and static icon assets.
  event.respondWith(
    caches.match(req).then((cached) => {
      if (cached) return cached;
      return fetch(req).then((resp) => {
        if (resp.ok && resp.type === "basic") {
          const copy = resp.clone();
          caches.open(CACHE_NAME).then((c) => c.put(req, copy));
        }
        return resp;
      });
    }),
  );
});

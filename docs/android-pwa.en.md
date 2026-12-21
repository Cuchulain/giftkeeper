[Česky](android-pwa.md) · **English**

# GiftKeeper on Android (PWA)

GiftKeeper is a progressive web app: in Chrome you can install it to the home screen, it behaves like a regular
app, works without a connection, and accepts links shared from other apps.

## Requirements

- The app must be reachable over **HTTPS** (see [reverse-proxy.en.md](reverse-proxy.en.md)); the exception applies only to `localhost`.
  Over plain HTTP on a local network the PWA cannot be installed.
- Chrome (or another Chromium-based browser) on Android. Sharing from other apps (Web Share Target) requires the app to be installed.

## Installing from Chrome

1. Open the app's address in Chrome and sign in.
2. Menu ⋮ → **Install app** (sometimes **Add to Home screen**), confirm.
3. The GiftKeeper icon appears on the home screen and in the app list; it opens full screen without an address bar.

The option may not appear right away; Chrome shows it only after you have used the site for a while.

## Sharing into the app (gift ideas)

After installation GiftKeeper appears in the system **Share** menu.

1. In a browser or a shopping app, open a product and choose *Share* → **GiftKeeper**.
2. GiftKeeper opens on the share screen (`/share`), picks the first link from the received title and text,
   and offers to save it as a gift idea. Fill in who the gift is for and save.
3. The idea stays visible only to you unless you change its visibility.

If the item does not show up in the share picker, uninstall the app and install it again (Chrome loads the manifest
with the share target at installation time). You can always paste the link manually into a new idea.

## Offline mode

- After the first load, the app shell (HTML, scripts, styles, icons) is stored and the app opens without the internet.
- Your account's data is stored on the device (IndexedDB). You can view and edit it offline.
- Changes are queued and sent at the next synchronization: at app start, when the connection is restored,
  when you return to the app, about every minute while the window is open, and when you press the sync button manually.
  Unsent changes are never silently overwritten; if someone has meanwhile edited the same field, a conflict dialog appears.
- Overviews (dashboard, season overview, statistics) are computed on the server to protect surprises; offline you will see
  their last downloaded state.
- The service worker never caches API responses (`/api/*`). Photos depend on the browser's regular cache, so they
  may not be displayed offline.

## Updating

A new version of the app is downloaded in the background and used the next time it is opened (or when the page is reloaded).
After a server update it is therefore enough to close the app and open it again. If it seems that an old version is running, close it
in the recent apps switcher and open it again.

## Removing data and the app

- **Signing out** in the app deletes that account's local data (IndexedDB), stored overviews, and the data cache.
  Unsent changes would be lost – synchronize first. If you use a shared phone, always sign out.
- **Uninstalling**: long-press the icon → *Uninstall* (or Android Settings → Apps → GiftKeeper).
- Delete the rest of the local data in Chrome: Settings → Site settings → All sites data and permissions →
  the app's address → *Clear*.
- The data on the server stays; it is deleted only in the administrator's part of the app.

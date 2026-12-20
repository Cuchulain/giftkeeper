// Background Sync handler, imported by the generated service worker (workbox `importScripts`).
// The page registers the `gk-sync` tag after local changes. When the browser fires it:
//  1. if a window is open, ask it to run the regular sync engine (push + pull + UI refresh);
//  2. otherwise flush the outbox directly (push only; the next app start pulls).
// The service worker never caches /api responses; it only sends queued operations.
/* eslint-env serviceworker */

const REGISTRY_DB = 'giftkeeper-registry';
const ENTITIES = ['group', 'person', 'season', 'event', 'event_recipient', 'gift'];

function idb(name, version) {
  return new Promise((resolve, reject) => {
    const req = version ? indexedDB.open(name, version) : indexedDB.open(name);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
    req.onupgradeneeded = () => {
      if (name === REGISTRY_DB) req.result.createObjectStore('session');
    };
  });
}

function wrap(request) {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

async function flushOutbox() {
  const reg = await idb(REGISTRY_DB, 1);
  const session = await wrap(reg.transaction('session').objectStore('session').get('current'));
  reg.close();
  if (!session || !session.userId || !session.csrf) return false;

  const db = await idb('giftkeeper-' + session.userId);
  try {
    const entries = await wrap(db.transaction('outbox').objectStore('outbox').getAll());
    const blocked = new Set();
    const batch = [];
    for (const e of entries) {
      const key = e.entity + ':' + e.id;
      if (e.conflict || e.rejected) blocked.add(key);
      else if (!blocked.has(key) && batch.length < 500) batch.push(e);
    }
    if (batch.length === 0) return true;

    const res = await fetch('/api/sync/push', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': session.csrf, Accept: 'application/json' },
      body: JSON.stringify({
        ops: batch.map((e) => ({
          op_id: e.op_id,
          entity: e.entity,
          id: e.id,
          action: e.action,
          base_version: e.base_version,
          base: e.base,
          changes: e.changes
        }))
      })
    });
    if (!res.ok) throw new Error('push failed: ' + res.status);
    const { results } = await res.json();
    const byOp = new Map(results.map((r) => [r.op_id, r]));

    const tx = db.transaction([...ENTITIES, 'outbox'], 'readwrite');
    const outbox = tx.objectStore('outbox');
    const done = new Set();
    for (const e of batch) {
      const r = byOp.get(e.op_id);
      if (r && (r.status === 'applied' || r.status === 'duplicate')) done.add(e.n);
    }
    for (const e of batch) {
      const r = byOp.get(e.op_id);
      if (!r) continue;
      if (r.status === 'applied' || r.status === 'duplicate') {
        outbox.delete(e.n);
        const stillQueued = entries.some((o) => o.entity === e.entity && o.id === e.id && !done.has(o.n));
        if (e.action === 'delete') tx.objectStore(e.entity).delete(e.id);
        else if (r.record && !stillQueued) tx.objectStore(e.entity).put(r.record);
      } else if (r.status === 'conflict') {
        outbox.put({ ...e, conflict: r.conflicts || [], server: r.record });
      } else if (r.error && r.error.error === 'not_found') {
        outbox.delete(e.n);
      } else {
        outbox.put({ ...e, rejected: r.error || { error: 'rejected', message: 'Rejected by server' } });
      }
    }
    await new Promise((resolve, reject) => {
      tx.oncomplete = resolve;
      tx.onerror = () => reject(tx.error);
    });
    return true;
  } finally {
    db.close();
  }
}

self.addEventListener('sync', (event) => {
  if (event.tag !== 'gk-sync') return;
  event.waitUntil(
    (async () => {
      const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
      if (windows.length > 0) {
        for (const w of windows) w.postMessage({ type: 'gk-sync' });
        return;
      }
      await flushOutbox(); // throwing makes the browser retry the sync later
    })()
  );
});

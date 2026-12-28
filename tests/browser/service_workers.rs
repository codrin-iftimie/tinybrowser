use serde_json::json;

use crate::fixture::{Page, ok};

const PAGE: &[u8] = b"<!doctype html><title>controlled</title>";

// https://w3c.github.io/ServiceWorker/#fetchevent-interface
const WORKER: &[u8] = br"
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  if (url.pathname === '/data') {
    event.respondWith(new Response('MOCKED-FROM-SW', {
      status: 201,
      headers: { 'content-type': 'text/plain', 'x-from': 'sw' },
    }));
  }
});
";

// https://w3c.github.io/ServiceWorker/#handle-fetch — a request of a controlled client is answered by the worker of its registration, and one the worker answers with nothing reaches the network.
#[test]
fn a_controlled_page_gets_the_response_its_worker_responds_with() {
    let mut page = Page::serve(
        "tinybrowser-service-worker-fetch",
        vec![
            ("/", ok("text/html", PAGE)),
            ("/sw.js", ok("text/javascript", WORKER)),
            ("/data", ok("text/plain", b"REAL-SERVER")),
            ("/untouched", ok("text/plain", b"REAL-SERVER")),
        ],
    );
    let outcome = page.evaluate(
        "(async () => {
          await navigator.serviceWorker.register('/sw.js');
          await navigator.serviceWorker.ready;
          if (navigator.serviceWorker.controller === null) {
            await new Promise(resolve => {
              navigator.serviceWorker.addEventListener('controllerchange', resolve);
            });
          }
          const mocked = await fetch('/data');
          const plain = await fetch('/untouched');
          return [
            mocked.status,
            mocked.headers.get('x-from'),
            await mocked.text(),
            await plain.text(),
          ];
        })()",
    );
    assert_eq!(outcome, json!([201, "sw", "MOCKED-FROM-SW", "REAL-SERVER"]));
}

use serde_json::json;

use crate::fixture::{PIXEL, Page, TestServer, evaluate, ok, open_page, poll_until, server};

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

// https://fetch.spec.whatwg.org/#concept-filtered-response-opaque — a worker's `fetch(request)` of a cross-origin no-cors image is an opaque response with no readable body, so the client's own dial has to answer the load.
const PASS_THROUGH: &[u8] = br"
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (event) => {
  if (event.request.url.endsWith('/logo.png')) event.respondWith(fetch(event.request));
});
";

#[test]
fn a_worker_passing_through_a_cross_origin_image_lets_it_load() {
    let foreign = TestServer::start(vec![("/logo.png", ok("image/png", PIXEL))], None);
    let page = format!(
        "<!doctype html><title>controlled</title><script>
          (async () => {{
            await navigator.serviceWorker.register('/sw.js');
            await navigator.serviceWorker.ready;
            if (navigator.serviceWorker.controller === null) {{
              await new Promise(resolve => navigator.serviceWorker.addEventListener('controllerchange', resolve));
            }}
            const image = new Image();
            image.src = 'http://{}/logo.png';
            await new Promise(resolve => {{ image.onload = resolve; image.onerror = resolve; }});
            window.__width = image.naturalWidth;
          }})();
        </script>",
        foreign.address()
    );
    let (listener, origin) = server();
    TestServer::serve_on(
        listener,
        vec![
            ("/", ok("text/html", page.as_bytes())),
            ("/sw.js", ok("text/javascript", PASS_THROUGH)),
        ],
    );
    let (_fixture, mut client, session) = open_page(
        "tinybrowser-service-worker-opaque",
        &format!("http://{origin}/"),
    );
    let width = poll_until("the cross-origin image to settle", || {
        let width = evaluate(
            &mut client,
            &session,
            "window.__width === undefined ? -1 : window.__width",
        );
        (width != json!(-1)).then_some(width)
    });
    assert_eq!(width, json!(1));
}

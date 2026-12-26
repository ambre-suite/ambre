// One browser page runs every wasm test of the crate, one test at a time. This
// module gives each test the page as the first one found it.
//
// The harness writes a line to the console before each test. At that line, the
// module takes back what the test before added: the listeners of the window and
// the document, the children and the attributes of the body, the address, the
// timers and the storage.

const PAGE = [window, document, document.documentElement, document.body, window.visualViewport];
const LINE = "Invoking test: ";

const add = EventTarget.prototype.addEventListener;
const remove = EventTarget.prototype.removeEventListener;
const every = window.setInterval;

let listeners = [];
let timers = [];
let running = null;

const attributes = (el) => [...el.attributes].map((a) => [a.name, a.value]);
const first = {
  children: new Set(document.body.childNodes),
  html: attributes(document.documentElement),
  body: attributes(document.body),
  address: location.href,
  title: document.title,
};

EventTarget.prototype.addEventListener = function (type, callback, options) {
  // A call with no receiver is a call on the window.
  const target = this ?? window;
  if (PAGE.includes(target)) listeners.push([target, type, callback, options]);
  return add.call(target, type, callback, options);
};

window.setInterval = function (...args) {
  const id = every.apply(window, args);
  timers.push(id);
  return id;
};

function restore(el, kept) {
  for (const { name } of [...el.attributes]) el.removeAttribute(name);
  for (const [name, value] of kept) el.setAttribute(name, value);
}

/// Takes back what the running test added, and names the next one.
export function next_test(name) {
  for (const [target, type, callback, options] of listeners) {
    remove.call(target, type, callback, options);
  }
  listeners = [];
  timers.forEach((id) => window.clearInterval(id));
  timers = [];
  for (const node of [...document.body.childNodes]) {
    if (!first.children.has(node)) node.remove();
  }
  restore(document.documentElement, first.html);
  restore(document.body, first.body);
  // Chrome drops a change of address in silence past 200 in ten seconds, and a
  // test that opens a document would then read the old one. So a test that
  // left the address alone costs none.
  if (location.href !== first.address || history.state !== null) {
    history.replaceState(null, "", first.address);
  }
  document.title = first.title;
  localStorage.clear();
  sessionStorage.clear();
  running = name;
}

/// The test the harness runs now. `undefined` when its line was never seen.
export function running_test() {
  return running ?? undefined;
}

const log = console.log;
console.log = function (...args) {
  if (typeof args[0] === "string" && args[0].startsWith(LINE)) {
    next_test(args[0].slice(LINE.length));
  }
  return log.apply(this, args);
};

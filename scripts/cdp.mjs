// Utilidad de pruebas: se conecta al WebView de MoHov por CDP (--remote-debugging-port=9222).
import fs from "node:fs";

const PORT = process.env.CDP_PORT || 9222;
const [cmd, ...args] = process.argv.slice(2);

async function getTarget() {
  const res = await fetch(`http://127.0.0.1:${PORT}/json`);
  const list = await res.json();
  const page = list.find((t) => t.type === "page" && t.url && t.url.includes("tauri"));
  if (!page) throw new Error("No se encontró la página de MoHov por CDP: " + JSON.stringify(list.map((t) => t.url)));
  return page;
}

let ws;
let seq = 0;
const pending = new Map();
const events = [];

function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
}

async function connect() {
  const target = await getTarget();
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", reject, { once: true });
  });
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(String(ev.data));
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(JSON.stringify(msg.error)));
      else resolve(msg.result);
    } else if (msg.method) {
      events.push(msg);
    }
  });
  await send("Runtime.enable");
  await send("Page.enable");
}

async function evaluate(expression, awaitPromise = true) {
  const res = await send("Runtime.evaluate", { expression, awaitPromise, returnByValue: true, userGesture: true });
  if (res.exceptionDetails) {
    const d = res.exceptionDetails;
    throw new Error("Excepción en la página: " + (d.exception?.description || d.text || JSON.stringify(d)));
  }
  return res.result?.value;
}

async function screenshot(file) {
  const res = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
  fs.writeFileSync(file, Buffer.from(res.data, "base64"));
  console.log("screenshot ->", file);
}

async function mouseClick(x, y, clickCount = 1) {
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount });
  await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount });
}

async function key(key, code, keyCode, modifiers = 0, text) {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers, text });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode, modifiers });
}

async function clickSelector(selector) {
  const rect = await evaluate(`(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return null; const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, text: (el.innerText || '').slice(0, 80) }; })()`);
  if (!rect) throw new Error("No se encontró el selector: " + selector);
  await mouseClick(rect.x, rect.y);
  return rect;
}

try {
  await connect();
  if (cmd === "eval") {
    const expression = args.join(" ");
    const value = await evaluate(expression);
    console.log(typeof value === "string" ? value : JSON.stringify(value, null, 2));
  } else if (cmd === "shot") {
    await screenshot(args[0] || "shot.png");
  } else if (cmd === "click") {
    const info = await clickSelector(args[0]);
    console.log("clicked", JSON.stringify(info));
  } else if (cmd === "mouse") {
    const [x, y] = args.map(Number);
    await mouseClick(x, y, Number(args[2] || 1));
    console.log("mouse click", x, y);
  } else if (cmd === "drag") {
    const [x1, y1, x2, y2] = args.map(Number);
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x1, y: y1 });
    await send("Input.dispatchMouseEvent", { type: "mousePressed", x: x1, y: y1, button: "left", buttons: 1, clickCount: 1 });
    for (let i = 1; i <= 10; i++) {
      await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x1 + ((x2 - x1) * i) / 10, y: y1 + ((y2 - y1) * i) / 10, button: "left", buttons: 1 });
      await new Promise((r) => setTimeout(r, 20));
    }
    await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x2, y: y2, button: "left", buttons: 0, clickCount: 1 });
    console.log("drag", x1, y1, "->", x2, y2);
  } else if (cmd === "key") {
    const [keyName, code, keyCode, modifiers, text] = args;
    await key(keyName, code, Number(keyCode), Number(modifiers || 0), text);
    console.log("key", keyName);
  } else if (cmd === "events") {
    console.log(JSON.stringify(events.slice(-40), null, 2));
  } else {
    console.error("Uso: node cdp.mjs eval <js> | shot <archivo> | click <selector> | mouse x y | key ... | events");
    process.exit(2);
  }
} catch (err) {
  console.error("CDP error:", err.message);
  process.exit(1);
} finally {
  try {
    ws?.close();
  } catch {}
}

"use strict";

const $ = id => document.getElementById(id);
const art = $("art");
const W = art.width, H = art.height;
const storageKey = "inkplate.orbit.v1";
let layers = [], selected = 0, tool = "move", gesture = null, opacityEditing = false;
const history = [], future = [];
function surface() {
  const canvas = document.createElement("canvas");
  canvas.width = W;
  canvas.height = H;
  return canvas;
}
function layer(name) {
  return {name, image: surface(), x: 0, y: 0, opacity: 1, visible: true};
}
function initialPoster() {
  const paper = layer("Paper"), plate = layer("Orbital lines"), type = layer("Lettering");
  let c = paper.image.getContext("2d");
  c.fillStyle = "#f3eacf";
  c.fillRect(0, 0, W, H);
  // Two inks over uncoated stock, with a curved line screen for the sphere.
  c = plate.image.getContext("2d");
  c.fillStyle = "#ec6949";
  c.beginPath(); c.arc(443, 395, 208, 0, Math.PI * 2); c.fill();
  c.save();
  c.beginPath(); c.arc(375, 446, 209, 0, Math.PI * 2); c.clip();
  c.translate(375, 446); c.rotate(-0.39);
  c.strokeStyle = "#173c69"; c.lineWidth = 4;
  for (let y = -380; y < 385; y += 8) {
    c.beginPath(); c.moveTo(-240, y);
    c.bezierCurveTo(-95, y + 85, 55, y - 156, 240, y - 22);
    c.stroke();
  }
  c.restore();
  c.strokeStyle = "#173c69"; c.lineWidth = 2;
  c.beginPath(); c.ellipse(404, 431, 320, 100, -.41, 0, Math.PI * 2); c.stroke();
  c.fillStyle = "#173c69";
  c.beginPath(); c.arc(680, 288, 9, 0, Math.PI * 2); c.fill();
  c = type.image.getContext("2d");
  c.fillStyle = c.strokeStyle = "#173c69";
  c.font = "bold 19px Consolas, monospace";
  c.fillText("FIELD STUDIES", 48, 63);
  c.textAlign = "right"; c.fillText("PLATE  01", W - 48, 63); c.textAlign = "left";
  c.fillRect(48, 82, W - 96, 2);
  c.font = "italic 108px Georgia, serif"; c.fillText("Orbit study", 42, 775);
  c.fillRect(48, 808, W - 96, 2);
  c.font = "18px Consolas, monospace"; c.fillText("CELESTIAL MECHANICS", 48, 848);
  c.textAlign = "right"; c.fillText("LINE / COLOR", W - 48, 848);
  layers = [paper, plate, type]; selected = 1;
}
function draw() {
  const c = art.getContext("2d");
  c.clearRect(0, 0, W, H);
  for (const l of layers) {
    if (l.visible) {
      c.globalAlpha = l.opacity;
      c.drawImage(l.image, l.x, l.y);
    }
  }
  c.globalAlpha = 1;
}
function snapshot() {
  return {layers: layers.map(l => ({...l})), selected};
}
function remember() {
  history.push(snapshot());
  if (history.length > 12) history.shift();
  future.length = 0;
}
function applySnapshot(state) {
  layers = state.layers; selected = state.selected;
  finish();
}
function save() {
  try {
    const items = layers.map(({image, ...rest}) => ({...rest, png: image.toDataURL()}));
    localStorage.setItem(storageKey, JSON.stringify({items, selected}));
    $("status").textContent = "Saved on this device";
  } catch {
    $("status").textContent = "Session only · export to keep a PNG";
  }
}
function finish() { render(); save(); }
function edit(change) { remember(); change(); finish(); }
function button(text, label, className, callback) {
  const b = document.createElement("button");
  b.textContent = text; b.className = className; b.title = label;
  b.setAttribute("aria-label", label); b.onclick = callback;
  return b;
}
function render() {
  draw();
  const list = $("layers");
  const scroll = list.scrollTop;
  list.replaceChildren();
  layers.forEach((l, index) => {
    const row = document.createElement("div");
    row.className = "layer" + (selected === index ? " selected" : "");
    const choose = button("", "Select " + l.name, "choose", () => { selected = index; render(); });
    choose.setAttribute("aria-pressed", String(index === selected));
    const thumb = document.createElement("canvas");
    thumb.width = 66; thumb.height = 74; thumb.className = "thumb";
    thumb.getContext("2d").drawImage(l.image, 0, 0, 66, 74);
    const name = document.createElement("span"); name.textContent = l.name;
    choose.append(thumb, name);
    const toggle = button(l.visible ? "◉" : "○", (l.visible ? "Hide " : "Show ") + l.name,
      "eye", () => edit(() => { l.visible = !l.visible; }));
    row.append(choose, toggle); list.prepend(row);
  });
  list.scrollTop = scroll;
  $("up").disabled = selected === layers.length - 1;
  $("down").disabled = selected === 0;
  $("remove").disabled = layers.length === 1;
  $("undo").disabled = history.length === 0;
  $("redo").disabled = future.length === 0;
  $("opacity").value = Math.round(layers[selected].opacity * 100);
  $("percent").textContent = $("opacity").value + "%";
}
function setTool(value) {
  tool = value;
  $("move").setAttribute("aria-pressed", String(tool === "move"));
  $("brush").setAttribute("aria-pressed", String(tool === "brush"));
  art.style.cursor = tool === "move" ? "move" : "crosshair";
  $("brush-settings").hidden = tool !== "brush";
  $("hint").textContent = tool === "move" ? "Drag the selected layer on the artboard." : "Paint directly on the selected layer.";
}
$("move").onclick = () => setTool("move");
$("brush").onclick = () => setTool("brush");
$("size").oninput = () => { $("size-out").textContent = $("size").value + " px"; };
$("undo").onclick = () => { if (history.length) { future.push(snapshot()); applySnapshot(history.pop()); } };
$("redo").onclick = () => { if (future.length) { history.push(snapshot()); applySnapshot(future.pop()); } };
document.addEventListener("keydown", event => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z" && !gesture) {
    event.preventDefault();
    $(event.shiftKey ? "redo" : "undo").click();
  }
});
$("add").onclick = () => edit(() => {
  let n = 1;
  while (layers.some(l => l.name === "Ink " + n)) n++;
  layers.splice(++selected, 0, layer("Ink " + n));
});
$("remove").onclick = () => edit(() => {
  layers.splice(selected, 1); selected = Math.min(selected, layers.length - 1);
});
function reorder(offset) {
  edit(() => {
    const [l] = layers.splice(selected, 1);
    selected += offset; layers.splice(selected, 0, l);
  });
}
$("up").onclick = () => reorder(1);
$("down").onclick = () => reorder(-1);
$("opacity").oninput = () => {
  if (!opacityEditing) { remember(); opacityEditing = true; }
  layers[selected].opacity = Number($("opacity").value) / 100;
  $("percent").textContent = $("opacity").value + "%"; draw();
};
$("opacity").onchange = () => { opacityEditing = false; finish(); };
function point(event) {
  const rect = art.getBoundingClientRect();
  return {x: (event.clientX - rect.left) * W / rect.width, y: (event.clientY - rect.top) * H / rect.height};
}
function ink(l, from, to) {
  const c = l.image.getContext("2d"), size = Number($("size").value);
  c.fillStyle = c.strokeStyle = $("color").value;
  c.lineWidth = size; c.lineCap = "round"; c.beginPath();
  if (from.x === to.x && from.y === to.y) {
    c.arc(to.x - l.x, to.y - l.y, size / 2, 0, Math.PI * 2); c.fill();
  } else {
    c.moveTo(from.x - l.x, from.y - l.y); c.lineTo(to.x - l.x, to.y - l.y); c.stroke();
  }
}
art.onpointerdown = event => {
  if (gesture || event.button !== 0) return;
  const l = layers[selected], p = point(event);
  if (!l.visible) { $("status").textContent = "Show the selected layer to edit it"; return; }
  art.setPointerCapture(event.pointerId); remember();
  gesture = {id: event.pointerId, last: p, l, tool};
  if (tool === "brush") {
    const copy = surface(); copy.getContext("2d").drawImage(l.image, 0, 0); l.image = copy;
    ink(l, p, p); draw();
  }
};
art.onpointermove = event => {
  if (gesture?.id !== event.pointerId) return;
  const {l, last} = gesture, p = point(event);
  if (gesture.tool === "brush") ink(l, last, p);
  else { l.x += p.x - last.x; l.y += p.y - last.y; }
  gesture.last = p; draw();
};
art.onlostpointercapture = event => {
  if (gesture?.id === event.pointerId) { gesture = null; finish(); }
};
function loadImage(src) {
  return new Promise((resolve, reject) => {
    const image = new Image(); image.onload = () => resolve(image); image.onerror = reject; image.src = src;
  });
}
$("import").onclick = () => $("file").click();
$("file").onchange = async () => {
  const file = $("file").files[0]; if (!file) return;
  const url = URL.createObjectURL(file);
  try {
    const img = await loadImage(url), l = layer(file.name);
    const scale = Math.min(1, W / img.width, H / img.height);
    const width = Math.round(img.width * scale), height = Math.round(img.height * scale);
    l.image.getContext("2d").drawImage(img, (W - width) / 2, (H - height) / 2, width, height);
    edit(() => { layers.splice(++selected, 0, l); });
  } catch { $("status").textContent = "Image could not open · try PNG or JPEG"; }
  finally { URL.revokeObjectURL(url); $("file").value = ""; }
};
$("export").onclick = () => art.toBlob(blob => {
  if (!blob) { $("status").textContent = "PNG export failed"; return; }
  const a = document.createElement("a"); a.download = "orbit-study.png";
  a.href = URL.createObjectURL(blob); a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 30000);
}, "image/png");
async function start() {
  document.querySelector("main").inert = document.querySelector("header").inert = true;
  initialPoster();
  try {
    const text = localStorage.getItem(storageKey);
    if (text) {
      const saved = JSON.parse(text);
      if (!saved.items.length || !saved.items[saved.selected]) throw Error();
      const restored = await Promise.all(saved.items.map(async ({png, ...data}) => {
        if (typeof png !== "string" || !png.startsWith("data:image/png;base64,")) throw Error();
        const l = {...layer(data.name), ...data};
        l.image.getContext("2d").drawImage(await loadImage(png), 0, 0); return l;
      }));
      layers = restored; selected = saved.selected; $("status").textContent = "Restored from this device";
    }
  } catch { $("status").textContent = "Opened sample · local save unavailable or unreadable"; }
  render();
  document.querySelector("main").inert = document.querySelector("header").inert = false;
}
start();

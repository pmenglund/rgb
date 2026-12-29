// SPDX-License-Identifier: MIT
"use strict";
const el = id => document.getElementById(id);
const board = el("board"), ctx = board.getContext("2d");
const key = location.hash.slice(1);
let project, tiles, sprites, current, room, tool = "paint", tile = "0", actor;
let undo = [], redo = [], cursor = [9, 9], stroke, saving = false;
const dirty = () => current && JSON.stringify(current.room) !== JSON.stringify(room);
const message = text => el("status").textContent = text;
const pressed = (button, value) => button.setAttribute("aria-pressed", value);

async function request(edit) {
  const response = await fetch("/rooms", {
    method: edit ? "POST" : "GET", headers: {"X-RGB": key, "Content-Type":"application/json"},
    body: edit && JSON.stringify(edit)
  });
  const data = await response.json();
  if (!response.ok) throw Error(data);
  return data;
}
async function image(url) {
  const img = new Image();
  img.src = url;
  await img.decode();
  return img;
}
function stamp(c, source, index, x, y, scale) {
  c.imageSmoothingEnabled = false;
  c.drawImage(source, index * 8, 0, 8, 8, x * scale, y * scale, scale, scale);
}
function icon(name) {
  return ({key:[tiles,11], chest:[tiles,12], hero:[sprites,0], bat:[sprites,2]})[name] || [tiles,0];
}
function draw() {
  if (!room) return;
  room.rows.forEach((line,y) => [...line].forEach((id,x) => stamp(ctx,tiles,parseInt(id,32),x,y,32)));
  if (el("grid").checked) {
    ctx.fillStyle = "#25252b44";
    for (let i=0; i<20; i++) {
      ctx.fillRect(32*i,0,1,576);
      ctx.fillRect(0,32*i,640,1);
    }
  }
  for (const [name,[x,y]] of Object.entries(room.objects || {})) {
    stamp(ctx,...icon(name),x,y,32);
    ctx.strokeStyle = name === actor ? "#cbef86" : "#faab45";
    ctx.lineWidth = 3;
    ctx.strokeRect(32*x+1.5,32*y+1.5,29,29);
  }
  const [x,y] = cursor;
  ctx.strokeStyle = "#83eafe";
  ctx.lineWidth = 2;
  ctx.strokeRect(x*32+1,y*32+1,30,30);
  el("position").textContent = "X " + x + " · Y " + y + " · Tile " + room.rows[y][x];
}
function update() {
  el("undo").disabled = saving || !undo.length;
  el("redo").disabled = saving || !redo.length;
  el("save").disabled = saving || !dirty();
  for (const id of ["paint","fill","pick"]) pressed(el(id), !actor && tool === id);
  for (const b of el("palette").children) pressed(b, !actor && b.value === tile);
  for (const b of el("objects").children) pressed(b, b.value === actor);
  for (const b of el("rooms").querySelectorAll("button")) pressed(b, b.value === current.name);
  el("selection").textContent = actor ? "Move " + actor : "Tile " + tile + " · " +
    ("17".includes(tile) ? "solid" : "walkable");
  message(saving ? "Saving…" : dirty() ? "Unsaved changes" : "Up to date");
  draw();
}
function button(parent, label, action, art) {
  const b = document.createElement("button");
  b.value = label;
  b.onclick = action;
  if (art) {
    const c = document.createElement("canvas");
    c.width = c.height = 8;
    stamp(c.getContext("2d"),...art,0,0,8);
    b.append(c);
  }
  if (parent !== "palette") b.append(label);
  b.title = parent === "palette" ? "Tile " + label : label;
  b.setAttribute("aria-label", b.title);
  el(parent).append(b);
}
function openRoom(doc) {
  if (saving || (dirty() && !confirm("Discard unsaved changes to " + current.name + "?"))) return;
  current = doc;
  room = structuredClone(doc.room);
  undo = []; redo = []; actor = stroke = null;
  el("objects").replaceChildren();
  for (const name of Object.keys(room.objects || {})) {
    button("objects",name,() => {actor = name; update();}, icon(name));
  }
  el("actors").hidden = !el("objects").childElementCount;
  update();
}
function history(from, to) {
  if (!saving && from.length) {
    to.push(room);
    room = from.pop();
    update();
  }
}
function choose(id) {
  tile = id.toLowerCase();
  actor = null;
  if (tool === "pick") tool = "paint";
  update();
}
function apply(x,y, sample=false) {
  if (!room || saving) return;
  const old = room.rows[y][x];
  if (sample || (!actor && tool === "pick")) return choose(old);
  if (!actor && old === tile) return;
  const next = structuredClone(room);
  if (actor) next.objects[actor] = [x,y];
  else {
    const cells = [[x,y]];
    while (cells.length) {
      const [a,b] = cells.pop();
      const line = next.rows[b];
      if (!line || line[a] !== old) continue;
      next.rows[b] = line.slice(0,a) + tile + line.slice(a+1);
      if (tool === "fill") cells.push([a-1,b],[a+1,b],[a,b-1],[a,b+1]);
    }
  }
  if (!stroke || !stroke.changed) {
    if (undo.length >= 100) undo.shift();
    undo.push(room);
    redo = [];
    if (stroke) stroke.changed = true;
  }
  room = next;
  update();
}
function point(event) {
  const r = board.getBoundingClientRect();
  cursor = [Math.min(19,Math.max(0,Math.floor((event.clientX-r.left)*20/r.width))),
            Math.min(17,Math.max(0,Math.floor((event.clientY-r.top)*18/r.height)))];
  draw();
}
board.oncontextmenu = event => event.preventDefault();
board.onpointerdown = event => {
  point(event);
  board.setPointerCapture(event.pointerId);
  if (!actor && tool === "paint" && event.button === 0) stroke = {};
  apply(...cursor,event.button === 2);
};
board.onpointermove = event => {point(event); if (stroke && event.buttons === 1) apply(...cursor);};
board.onlostpointercapture = () => stroke = null;
board.onkeydown = event => {
  const [x,y] = cursor;
  const moves = {ArrowLeft:[Math.max(0,x-1),y],ArrowRight:[Math.min(19,x+1),y],
    ArrowUp:[x,Math.max(0,y-1)],ArrowDown:[x,Math.min(17,y+1)]};
  if (event.key === " ") apply(x,y);
  else if (moves[event.key]) cursor = moves[event.key];
  else return;
  event.preventDefault();
  draw();
};
el("undo").onclick = () => history(undo,redo);
el("redo").onclick = () => history(redo,undo);
el("grid").onchange = draw;
el("save").onclick = async () => {
  if (sprites && room.rows.some((line,y) => [...line].some((v,x) =>
      "17".includes(v) && !"17".includes(current.room.rows[y][x]))) &&
      !confirm("New walls may block a checkpoint and restart the player. Save this room?")) return;
  saving = true; update();
  try {
    const result = await request({...current,room});
    current.room = room;
    current.revision = result.revision;
    saving = false; update(); message("Saved " + current.name);
  } catch (err) {
    saving = false; update(); message(err.message);
  }
};
window.onbeforeunload = event => {
  if (dirty() || (el("art").open && !el("saveArt").disabled)) { event.preventDefault(); event.returnValue = ""; }
};
async function start() {
  project = await request();
  tiles = await image(project.tiles);
  if (project.sprites) sprites = await image(project.sprites);
  for (const doc of project.rooms) button("rooms",doc.name,() => openRoom(doc));
  for (const id of ["paint","fill","pick"]) {
    el(id).onclick = () => {tool = id; actor = null; update();};
  }
  for (const id of sprites ? "0123456789abcdefghijklmnopqrstuv" : "0134567") {
    button("palette",id,() => choose(id),[tiles,parseInt(id,32)]);
  }
  if (project.art) setupArt(project.player && await image(project.player));
  openRoom(project.rooms[0]);
}
function setupArt(player) {
  const dialog = el("art"), select = el("sheet"), grid = el("pixels");
  const sheets = {"tiles.png": tiles, "sprites.png": sprites, "player.png": player};
  const preview = el("preview").getContext("2d");
  let width, height, ink = 3, source, index, original, edits, history, selected;
  const changed = () => edits.some(v => v !== ".");
  const discard = () => !edits || !changed() || confirm("Discard unsaved pixels?");
  const color = shade => "rgb(" + Array(3).fill(255-85*shade).join(",") + ")";
  function paintPixel(i) {
    const x = i%width, y = Math.floor(i/width);
    const rgb = edits[i] === "." ? original.data.slice(i*4,i*4+3) : Array(3).fill(255-85*edits[i]);
    const b = grid.children[i];
    b.style.background = "rgb(" + rgb.join(",") + ")";
    b.setAttribute("aria-label", "Column "+(x+1)+", row "+(y+1)+", RGB "+rgb.join(" "));
    if (edits[i] !== ".") {
      preview.fillStyle = color(edits[i]);
      preview.fillRect(x,y,1,1);
    }
  }
  function controls() {
    el("back").disabled = !history.length;
    el("saveArt").disabled = !changed();
    for (const b of el("shades").querySelectorAll("button[value]")) pressed(b, Number(b.value) === ink);
  }
  function render() {
    preview.putImageData(original,0,0);
    for (let i=0; i<edits.length; i++) paintPixel(i);
    controls();
  }
  let drag;
  function paint(i, gesture) {
    if (saving || edits[i] === ink) return;
    if (!gesture.changed) {
      history.push(edits.slice());
      if (history.length>100) history.shift();
      gesture.changed = true;
    }
    edits[i] = ink;
    paintPixel(i);
  }
  function move(event) {
    if (!drag || event.pointerId !== drag.id) return;
    const r = grid.getBoundingClientRect();
    const x = Math.floor((event.clientX-r.left)*width/r.width);
    const y = Math.floor((event.clientY-r.top)*height/r.height);
    if (x<0 || x>=width || y<0 || y>=height) {
      drag.last = null;
      return;
    }
    const [a,b] = drag.last || [x,y];
    const n = Math.max(1,Math.abs(x-a),Math.abs(y-b));
    for (let k=1; k<=n; k++) {
      paint(Math.round(b+(y-b)*k/n)*width + Math.round(a+(x-a)*k/n), drag);
    }
    drag.last = [x,y];
    controls();
  }
  grid.onpointerdown = event => {
    if (saving || drag || event.button !== 0) return;
    grid.setPointerCapture(event.pointerId);
    drag = {id:event.pointerId};
    move(event);
  };
  grid.onpointermove = move;
  grid.onlostpointercapture = grid.onpointerup = grid.onpointercancel = event => {
    if (drag && drag.id === event.pointerId) drag = null;
  };
  function load() {
    drag = null;
    selected = select.value;
    const [file, tile] = selected.split("/");
    source = file;
    index = Number(tile);
    const actor = source === "metasprite.json" && project.metasprite;
    width = preview.canvas.width = actor ? actor.width : 8;
    height = preview.canvas.height = actor ? actor.height : 8;
    preview.canvas.style.width = 56*width/Math.max(width,height)+"px";
    preview.canvas.style.transform = "";
    el("mirror").hidden = !actor;
    pressed(el("mirror"), false);
    if (actor) {
      [...actor.frames[index]].forEach((v,i) => {
        preview.fillStyle = color(v);
        preview.fillRect(i%width,Math.floor(i/width),1,1);
      });
      el("artStatus").textContent = (width*height/64)+" of 40 sprites · "+(width/8)+
        " of 10 per scanline. White is transparent. Both directions update together.";
    } else {
      stamp(preview,sheets[source],index,0,0,8);
      el("artStatus").textContent = "Changes apply to every use of this artwork.";
    }
    original = preview.getImageData(0,0,width,height);
    history = [];
    edits = Array(width*height).fill(".");
    grid.replaceChildren();
    grid.style.gridTemplateColumns = "repeat("+width+",1fr)";
    grid.style.width = "max("+(100*width/Math.max(width,height))+"%,"+(width*19-1)+"px)";
    grid.parentElement.scrollTo(0,0);
    for (let i=0; i<width*height; i++) {
      const b = document.createElement("button");
      b.onclick = event => {
        // Pointer strokes already painted on press. Keyboard activation fires a click.
        if (event.detail === 0) { paint(i,{}); controls(); }
      };
      grid.append(b);
    }
    render();
  }
  for (const [name,img] of Object.entries(sheets)) {
    if (!img) continue;
    for (let i=0; i<img.width/8; i++) {
      if (player && name==="tiles.png" && i===2) continue;
      const label = name==="tiles.png" ? "Tile "+i.toString(32) : name==="player.png" ? "Player" :
        (!project.metasprite && ["Hero 1","Hero 2","Bat 1","Bat 2"][i]) || "Sprite "+i;
      select.add(new Option(label,name+"/"+i));
    }
  }
  if (project.metasprite) {
    const {frames,width,height} = project.metasprite;
    frames.forEach((_,i) => select.add(new Option(
      "Pose "+(i+1)+" · "+width+"×"+height,"metasprite.json/"+i)));
    el("editCharacter").hidden = false;
    el("editCharacter").onclick = () => {
      if (saving) return;
      select.value = "metasprite.json/0";
      load();
      dialog.showModal();
    };
    el("mirror").onclick = () => {
      const flip = el("mirror").getAttribute("aria-pressed") !== "true";
      pressed(el("mirror"), flip);
      preview.canvas.style.transform = flip ? "scaleX(-1)" : "";
    };
  }
  for (let i=0; i<4; i++) {
    const b = document.createElement("button");
    b.value = i;
    b.style.background = color(i);
    b.setAttribute("aria-label",["White","Light gray","Dark gray","Black"][i]);
    b.onclick = () => {if (!saving) {ink=i; controls();}};
    el("shades").insertBefore(b,el("preview"));
  }
  el("artTools").hidden=false;
  el("editArt").onclick = () => {
    if (saving) return;
    const [img,n] = actor ? icon(actor) : [tiles,parseInt(tile,32)];
    select.value=(img===tiles?"tiles.png/":"sprites.png/")+n;
    load();
    dialog.showModal();
  };
  select.onchange = () => { if (discard()) load(); else select.value=selected; };
  el("back").onclick = () => { if (!saving && history.length) { edits=history.pop(); render(); } };
  dialog.oncancel = e => { if (saving || !discard()) e.preventDefault(); };
  el("cancel").onclick = () => { if (!saving && discard()) dialog.close(); };
  el("saveArt").onclick = async () => {
    if (saving || !changed()) return;
    saving=true;
    select.disabled=el("saveArt").disabled=true;
    try {
      const result = await request({sheet:source,tile:index,pixels:edits.join(""),revision:project.art[source]});
      if (result.metasprite) {
        project.metasprite = result.metasprite;
      } else {
        const img = await image(result.image);
        sheets[source]=img;
        if (source==="tiles.png") tiles=img;
        if (source==="sprites.png") sprites=img;
      }
      project.art[source]=result.revision;
      for (const b of el("palette").children) stamp(b.firstChild.getContext("2d"),tiles,parseInt(b.value,32),0,0,8);
      for (const b of el("objects").children) stamp(b.firstChild.getContext("2d"),...icon(b.value),0,0,8);
      dialog.close();
      draw();
      message(dirty() ? "Artwork saved · room unsaved" : "Artwork saved");
    } catch (err) { el("artStatus").textContent=err.message; }
    finally { saving=false; select.disabled=false; render(); }
  };
}
const ready = start();
ready.catch(err => message(err.message));

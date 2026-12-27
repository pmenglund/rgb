// SPDX-License-Identifier: MIT
"use strict";
const el = id => document.getElementById(id);
const token = location.hash.slice(1);
const statusText = text => el("status").textContent = text;
const shade = ["#fff","#aaa","#555","#000"];
const defaults = {door:8, switch:10, pickup:12, npc:14, enemy:14, beacon:16};
const active = (button, on) => button.setAttribute("aria-pressed", on);
const button = (text, fn, on) => {
  const b = document.createElement("button");
  b.textContent = text;
  b.onclick = fn;
  if (on) b.className = "active";
  return b;
};
let data, revision, baseline, saving = false, index = 0, selected = -1;
let tool = "paint", art = false, grid = false, tile = 1, ink = 3;
let cursor = [2,9], pixel = [0,0], undo = [], redo = [];
const room = () => data.rooms[index];
const object = () => room().objects[selected];
const snapshot = () => JSON.stringify(data);
const dirty = () => data && snapshot() !== baseline;
async function request(body) {
  const res = await fetch("/world",{method:body ? "POST":"GET",headers:{"X-RGB":token,"Content-Type":"application/json"},body:body && JSON.stringify(body)});
  const result = await res.json();
  if (!res.ok) throw Error(result);
  return result;
}
function change(fn) {
  if (saving) return;
  const previous = snapshot();
  fn();
  if (previous !== snapshot()) {
    undo.push(previous);
    if (undo.length > 80) undo.shift();
    redo = [];
    statusText(dirty() ? "Unsaved changes" : "No changes");
  }
  render();
}
function restore(from,to) {
  if (!from.length || saving) return;
  to.push(snapshot());
  data = JSON.parse(from.pop());
  selectRoom(Math.min(index,data.rooms.length-1));
  statusText(dirty() ? "Unsaved changes" : "No changes");
}
function selectRoom(i) {
  index = i;
  selected = -1;
  cursor = [...room().spawn];
  tool = "paint";
  art = false;
  if (tile >= 32) tile = 0;
  el("bank").value = "0";
  render();
}
function draw(ctx,id,x,y,scale,sprite=false) {
  const pixels = data.art[id];
  if (!pixels) return;
  for (let i=0; i<64; ++i) {
    if (sprite && pixels[i]==="0") continue;
    ctx.fillStyle = shade[pixels[i]];
    ctx.fillRect(x+(i%8)*scale,y+Math.floor(i/8)*scale,scale,scale);
  }
}
function outline(ctx,[x,y],size,color) {
  ctx.strokeStyle=color;
  ctx.lineWidth=3;
  ctx.strokeRect(x*size+1.5,y*size+1.5,size-3,size-3);
}
function paintBoard() {
  const ctx = el("board").getContext("2d");
  room().rows.forEach((line,y)=>[...line].forEach((c,x)=>draw(ctx,parseInt(c,32),32*x,32*y,4)));
  if (grid) {
    ctx.fillStyle="#35474840";
    for(let i=0;i<20;i++){ctx.fillRect(i*32,0,1,576);ctx.fillRect(0,i*32,640,1);}
  }
  const [sx,sy] = room().spawn;
  draw(ctx,32,sx*32,sy*32,4,true);
  outline(ctx,room().spawn,32,"#189c76");
  room().objects.forEach((o,i)=>{
    draw(ctx,o.kind==="enemy"?36:o.tile,o.x*32,o.y*32,4,o.kind==="enemy");
    if(i===selected)outline(ctx,[o.x,o.y],32,"#eb7920");
  });
  outline(ctx,cursor,32,"#3594e9");
}
function bank() {
  const first = Number(el("bank").value);
  el("palette").replaceChildren();
  for(let i=first;i<first+(first===32?8:32);i++){
    const b=button("",()=>{tile=i;tool="paint";if(i>=32)art=true;render();},i===tile);
    const c=document.createElement("canvas");
    c.width=c.height=8;
    draw(c.getContext("2d"),i,0,0,1);
    b.title="Tile "+i;
    b.setAttribute("aria-label",b.title);
    b.append(c);
    el("palette").append(b);
  }
}
function properties(o) {
  el("details").hidden=!o;
  if(!o)return;
  const door=o.kind==="door", enemy=o.kind==="enemy", gate=door||o.kind==="beacon";
  el("object").textContent=o.kind+" · "+o.x+", "+o.y;
  el("destination").hidden=!door;
  el("appearance").hidden=enemy;
  el("conversation").hidden=enemy;
  el("target").replaceChildren(...data.rooms.map(r=>new Option(r.name,r.name)));
  el("target").value=o.target;
  for(const k of ["tile","text","locked"])el(k).value=o[k];
  el("bits").replaceChildren();
  if(!enemy)for(const [key,title] of [["need","Require on"],["give",gate?"Require off":o.kind==="switch"?"Toggle":"Turn on"]]){
    const field=document.createElement("div");
    field.className="row";
    for(let i=0;i<8;i++){
      const b=button(String(i+1),()=>change(()=>{o[key]^=1<<i;}),o[key]&(1<<i));
      active(b,Boolean(o[key]&(1<<i)));
      b.setAttribute("aria-label",title+" "+(i+1));
      field.append(b);
    }
    el("bits").append(title,field);
  }
  el("objectTip").textContent=enemy?"Leave two cells to the right for this sentry. Contact resets the room.":gate?"Match the selected lamps to open this gate.":"Select one or more lamps to control.";
}
function render(){
  const r=room();
  const limit=data.version===2?24:12;
  el("count").textContent=data.rooms.length+" / "+limit;
  el("used").textContent=r.objects.length+" / 8";
  el("heading").textContent=art?"Pixel editor":r.name;
  el("rooms").replaceChildren(...data.rooms.map((v,i)=>{
    const b=button(v.name,()=>selectRoom(i),i===index);
    const n=document.createElement("small");
    n.textContent=String(i+1).padStart(2,"0");
    b.title="Save ID "+(v.id??i);
    b.prepend(n);
    return b;
  }));
  el("connections").textContent=r.objects.filter(o=>o.kind==="door").map(o=>"→ "+o.target).join("\n")||"No outgoing doors";
  el("objects").replaceChildren(...r.objects.map((o,i)=>button(o.kind+"  ·  "+o.x+", "+o.y+(o.target?" → "+o.target:""),()=>{
    selected=i;cursor=[o.x,o.y];tool="select";art=false;render();
  },i===selected)));
  el("add").disabled=data.rooms.length>=limit||data.next_id>=255;
  el("reorder").hidden=data.version!==2;
  el("earlier").disabled=index===0;
  el("later").disabled=index===data.rooms.length-1;
  el("identity").textContent=data.version===2?"Save ID "+r.id+(index===0?" · Starting room":""):"Legacy saves use room order";
  el("remove").disabled=data.rooms.length<=1;
  el("place").disabled=r.objects.length>=8;
  el("save").disabled=saving||!dirty();
  el("undo").disabled=saving||!undo.length;
  el("redo").disabled=saving||!redo.length;
  el("mapTools").hidden=el("board").hidden=art;
  el("artpad").hidden=el("ink").hidden=!art;
  active(el("world"),!art);active(el("art"),art);active(el("grid"),grid);
  for(const id of ["paint","spawn","select","place"])active(el(id),tool===id);
  el("position").textContent=art?"Tile "+tile+" · Pixel "+pixel.join(", "):"Cell "+cursor.join(", ")+" · Tile "+tile;
  el("tip").textContent=art?"Draw with a shade":({paint:"Paint terrain",spawn:"Choose an entry point",select:"Select an object, then its new cell",place:"Click to place "+el("kind").value})[tool];
  if(art){
    const ctx=el("pixels").getContext("2d");
    draw(ctx,tile,0,0,40);
    outline(ctx,pixel,40,"#3892ff");
    el("ink").replaceChildren(...shade.map((color,i)=>{
      const b=button("",()=>{ink=i;render();},i===ink);
      b.setAttribute("aria-label","Shade "+i);
      b.style.background=color;
      return b;
    }));
    for(const k of ["frames","ticks"])el(k).value=data[k];
  }else paintBoard();
  bank();
  properties(object());
}
function apply(){
  if(art){
    const at=pixel[1]*8+pixel[0];
    change(()=>{const a=data.art[tile];data.art[tile]=a.slice(0,at)+ink+a.slice(at+1);});
    return;
  }
  const [x,y]=cursor,r=room();
  const found=r.objects.findIndex(o=>o.x===x && o.y===y);
  if(tool==="select" && found!==-1){selected=found;render();return;}
  if(tool==="paint"){
    if(tile>=32)return statusText("Choose a background tile.");
    if((x===0||x===19||y===0||y===17)&&![1,7].includes(tile))return statusText("Keep the outer wall closed.");
    change(()=>{const row=r.rows[y];r.rows[y]=row.slice(0,x)+tile.toString(32)+row.slice(x+1);});
    return;
  }
  if(found!==-1 || "17".includes(r.rows[y][x]))return statusText("Choose clear floor.");
  if(tool==="spawn")return change(()=>r.spawn=[x,y]);
  if(r.spawn[0]===x && r.spawn[1]===y)return statusText("Move the room spawn first.");
  if(tool==="place" && r.objects.length<8){
    const kind=el("kind").value;
    return change(()=>{
      const dest=data.rooms.find(other=>other!==r)||r;
      selected=r.objects.push({kind,x,y,tile:defaults[kind],need:0,give:["switch","pickup"].includes(kind)?1:0,
        target:kind==="door"?dest.name:"",text:"",locked:""})-1;
      tool="select";
    });
  }
  if(object())change(()=>Object.assign(object(),{x,y}));
}
function controls(id,w,h){
  const canvas=el(id);
  function point(e){
    const b=canvas.getBoundingClientRect();
    const x=Math.floor((e.clientX-b.left)*w/b.width),y=Math.floor((e.clientY-b.top)*h/b.height);
    if(x<0||x>=w||y<0||y>=h)return;
    if(art)pixel=[x,y];else cursor=[x,y];
    apply();
  }
  canvas.onpointerdown=e=>{canvas.focus();point(e);};
  canvas.onpointermove=e=>{if(e.buttons===1 && (art||tool==="paint"))point(e);};
  canvas.onkeydown=e=>{
    const d={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
    if(d){
      const p=art?pixel:cursor;
      p[0]=Math.max(0,Math.min(w-1,p[0]+d[0]));
      p[1]=Math.max(0,Math.min(h-1,p[1]+d[1]));
      render();
    }else if(e.key===" ")apply();else return;
    e.preventDefault();
  };
}
function roomName(previous=""){
  const name=prompt("Room name",previous)?.trim();
  if(!name)return;
  if(!/^[A-Za-z0-9 _-]{1,24}$/.test(name)||data.rooms.some(r=>r.name.toLowerCase()===name.toLowerCase()&&r.name!==previous)){
    statusText("Use a unique room name up to 24 characters.");return;
  }
  return name;
}
function saveRisk(previous, edited){
  for(const [i,r] of previous.rooms.entries()){
    const now=previous.version===2?edited.rooms.find(a=>a.id===r.id):edited.rooms[i];
    if(!now||previous.version===1&&now.name!==r.name)
      return "Existing checkpoints may lose their room or open in another room.";
    if(now.rows.some((row,y)=>[...row].some((c,x)=>"17".includes(c)&&!"17".includes(r.rows[y][x]))))
      return "New walls may block saved positions. Affected players may restart at spawn.";
    const gates=room=>JSON.stringify(room.objects.map(o=>[o.kind,o.need,o.give]));
    if(gates(now)!==gates(r))return "Changed objects or lamp rules may invalidate saved progress.";
  }
  return "";
}
function events(){
  controls("board",20,18);controls("pixels",8,8);
  for(const id of ["paint","spawn","select","place"])el(id).onclick=()=>{tool=id;art=false;render();};
  el("grid").onclick=()=>{grid=!grid;render();};
  el("world").onclick=()=>{art=false;el("bank").value="0";if(tile>=32)tile=0;render();};
  el("art").onclick=()=>{art=true;render();};
  el("bank").onchange=()=>{tile=Number(el("bank").value);if(tile>=32)art=true;render();};
  el("add").onclick=()=>{
    const name=roomName();if(!name)return;
    change(()=>{
      const rows=Array.from({length:18},(_,i)=>i===0||i===17?"1".repeat(20):"1"+"0".repeat(18)+"1");
      const deck={name,rows,spawn:[2,9],objects:[]};
      if(data.version===2)deck.id=data.next_id++;
      data.rooms.push(deck);selectRoom(data.rooms.length-1);
    });
  };
  for(const [id,offset] of [["earlier",-1],["later",1]]){
    el(id).onclick=()=>change(()=>{
      const to=index+offset;
      [data.rooms[index],data.rooms[to]]=[data.rooms[to],data.rooms[index]];
      selectRoom(to);
    });
  }
  el("rename").onclick=()=>{
    const old=room().name,name=roomName(old);if(!name)return;
    change(()=>{
      for(const r of data.rooms)for(const o of r.objects)if(o.target===old)o.target=name;
      room().name=name;
    });
  };
  el("remove").onclick=()=>{
    const r=room();
    if(data.rooms.some(other=>other!==r && other.objects.some(o=>o.target===r.name)))return statusText("Redirect incoming doors before deleting this room.");
    if(confirm("Delete "+r.name+" and its objects?"))change(()=>{data.rooms.splice(index,1);selectRoom(0);});
  };
  el("erase").onclick=()=>change(()=>{room().objects.splice(selected,1);selected=-1;});
  for(const k of ["tile","frames","ticks","text","locked","target"]){
    const input=el(k);
    input.onchange=()=>{
      if(!input.checkValidity()||input.value===""&&input.type==="number"){input.reportValidity();return;}
      const value=input.type==="number"?input.valueAsNumber:k==="target"?input.value:input.value.toUpperCase().replace(/\n/g," ");
      change(()=>{(["ticks","frames"].includes(k)?data:object())[k]=value;});
    };
  }
  el("undo").onclick=()=>restore(undo,redo);
  el("redo").onclick=()=>restore(redo,undo);
  el("save").onclick=async()=>{
    if(saving||!dirty())return;
    const risk=saveRisk(JSON.parse(baseline),data);
    if(risk&&!confirm(risk+" Save anyway?"))return;
    saving=true;render();
    try{
      const res=await request({world:data,revision});revision=res.revision;baseline=snapshot();undo=[];redo=[];statusText("World saved");
    }catch(error){statusText(error.message);}finally{saving=false;render();}
  };
  window.onbeforeunload=e=>{if(dirty()){e.preventDefault();e.returnValue="";}};
  window.onkeydown=e=>{if((e.metaKey||e.ctrlKey)&&e.key==="s"){e.preventDefault();el("save").click();}};
  setInterval(()=>{if(art)draw(el("preview").getContext("2d"),32+Math.floor(performance.now()*0.06/data.ticks)%data.frames,0,0,1);},40);
}
const ready=request().then(result=>{
  data=result.world;revision=result.revision;baseline=snapshot();events();selectRoom(0);statusText("Ready");
}).catch(error=>statusText(error.message));

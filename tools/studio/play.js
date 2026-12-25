// SPDX-License-Identifier: MIT
"use strict";
const el=id=>document.getElementById(id);
const key=location.hash.slice(1);
const controls=["ArrowRight","ArrowLeft","ArrowUp","ArrowDown","KeyX","KeyZ","Space","Enter"];
const hex=(n,width=4)=>n.toString(16).padStart(width,"0").toUpperCase();
const message=text=>el("status").textContent=text;
let mask=0, playing=false, busy=false, recording=false, finished=false, timer, unsaved=false;
async function post(data) {
  const r=await fetch("/frame",{method:"POST",headers:{"X-RGB":key,"Content-Type":"application/json"},body:JSON.stringify(data)});
  const result=await r.json();
  if(!r.ok)throw Error(result);
  return result;
}
function pause(text){
  playing=false;
  clearTimeout(timer);
  el("run").textContent="Play";
  message(text);
}
function buttons(){
  for(const id of ["step","skip","mark","save"])el(id).disabled=finished||playing||busy;
  el("run").disabled=finished||(!playing&&busy);
}
function show(data,addr){
  el("display").src=data.image;
  el("frame").textContent="Frame "+data.frame;
  const fields=Object.entries(data.state||{});
  el("state").replaceChildren(...fields.map(([name,value])=>{
    const div=document.createElement("div"),v=document.createElement("strong");
    v.textContent=String(value);div.append(name,v);
    return div;
  }));
  if(!fields.length)el("state").textContent="Room loading…";
  if(recording)return;
  if(el("field").options.length===1)for(const [name] of fields)el("field").add(new Option(name,name));
  el("regs").textContent=Object.entries(data.registers).map(([k,v],i)=>(i===0?"":i%3?"   ":"\n")+k.padEnd(2)+" "+hex(v)).join("");
  const bytes=data.memory,ctx=el("heat").getContext("2d");
  el("bytes").textContent=Array.from({length:8},(_,i)=>hex(addr+8*i)+"  "+bytes.slice(i*8,i*8+8).map(b=>hex(b,2)).join(" ")).join("\n");
  bytes.forEach((v,i)=>{ctx.fillStyle="rgb(45,"+(56+v*0.75)+","+(68+v*0.49)+")";ctx.fillRect(i,0,1,1);});
  const s=data.sample;
  el("stats").textContent="Sprites "+s.sprites+"/40 · Line "+s.line+"/10 · "+s.longest+" cycles · "+s.stretched+" long frames";
}
async function advance(frames){
  if(busy||finished)return;
  busy=true;buttons();
  const began=performance.now();
  try{
    const text=el("address").value,field=el("field").value;
    if(!/^[a-fA-F0-9]{1,4}$/.test(text)||parseInt(text,16)>0xffc0)throw Error("Use an address from 0000 to FFC0.");
    const address=parseInt(text,16);
    const raw=el("value").value.trim();
    if(field&&!/^(true|false|[0-9]{1,5})$/.test(raw))throw Error("Use true, false or a nonnegative integer.");
    const value=raw==="true"?true:raw==="false"?false:Number(raw);
    const data=await post({frames,mask,address,field,value});
    if(!data.frame){
      recording=Boolean(data.name);
      el("capture").hidden=!recording;
      el("debug").hidden=el("breakpoint").hidden=recording;
      el("title").textContent=recording?"Record · "+data.name:"RGB Pocket · Debugger";
      el("help").textContent=recording?"RGB Pocket core · rgb test clock · fresh battery":"RGB Pocket core · frame breakpoints · fresh battery";
      if(recording)el("path").textContent="tests/"+data.name+".json";
      message("Paused");
    }
    if(recording&&frames)unsaved=true;
    show(data,address);
    if(data.stopped)pause("Breakpoint · "+field+" = "+value);
    if(playing)timer=setTimeout(()=>advance(1),Math.max(0,16.74-(performance.now()-began)));
  }catch(e){pause(e.message);}finally{busy=false;buttons();}
}
el("run").onclick=()=>{
  if(playing){pause("Paused");buttons();return;}
  playing=true;el("run").textContent="Pause";message(recording?"Recording":"Running");advance(1);
};
el("step").onclick=()=>advance(1);
el("skip").onclick=()=>advance(10);
el("address").onchange=()=>{if(!playing)advance(0);};
for(const action of ["mark","save"])el(action).onclick=async()=>{
  busy=true;buttons();
  try{
    const data=await post({action});
    finished=data.saved;
    el("count").textContent=data.checkpoints+" checkpoints";
    if(finished)unsaved=false;
    message(finished?"Saved · run rgb test":"Checkpoint added");
  }catch(e){message(e.message);}finally{busy=false;buttons();}
};
function keys(e){
  if(e.type==="keydown"&&(["INPUT","SELECT","TEXTAREA"].includes(e.target.tagName)||e.metaKey||e.ctrlKey))return;
  if(e.code==="KeyP"&&e.type==="keydown"&&!e.repeat)el("run").click();
  if(e.code==="Enter" && e.target.tagName==="BUTTON" && e.target.matches(":focus-visible"))return;
  const i=controls.indexOf(e.code);
  if(i<0)return;
  e.preventDefault();
  if(e.type==="keydown")mask|=1<<i;else mask&=~(1<<i);
  el("buttons").textContent=["→","←","↑","↓","A","B","Select","Start"].filter((_,k)=>mask&(1<<k)).join(" ");
}
window.onkeydown=window.onkeyup=keys;
window.onblur=()=>{mask=0;el("buttons").textContent="";if(playing){pause("Paused");buttons();}};
window.onbeforeunload=e=>{if(unsaved){e.preventDefault();e.returnValue="";}};
const ready=advance(0);

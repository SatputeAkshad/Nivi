// What every page uses: building elements, talking to the app, remembering,
// moving between pages, and the closed island.
const $=s=>document.querySelector(s);
const el=(tag,attrs={},...kids)=>{const n=document.createElement(tag);for(const[k,v]of Object.entries(attrs)){if(v==null||v===false)continue;if(k.startsWith('on'))n[k]=v;else if(k==='class')n.className=v;else if(k==='value'||k==='checked'||k==='disabled')n[k]=v;else n.setAttribute(k,v)}n.append(...kids.flat().filter(x=>x!=null&&x!==false));return n};
const load=(k,d)=>{try{return JSON.parse(localStorage.getItem(k))??d}catch{return d}};
const save=(k,v)=>{try{localStorage.setItem(k,JSON.stringify(v))}catch{}};

// ---- the app behind the page
const send=(cmd,more={})=>window.ipc?.postMessage(JSON.stringify({cmd,...more}));
let asked=0;const waiting=new Map();
const call=(cmd,more={})=>new Promise((yes,no)=>{if(!window.ipc)return no(Error('Only works in the app.'));const id=++asked;waiting.set(id,{yes,no});send(cmd,{...more,id})});
window.reply=(id,r)=>{const w=waiting.get(id);if(!w)return;waiting.delete(id);r.ok?w.yes(r.value):w.no(Error(r.error))};

let pc={music:null,clips:[],files:[],agents:{sessions:[],asks:[],alerts:0},keys:[],screen:{},today:'',cpu:0,memory:0,disk:0,free:0,battery:null,network:null,volume:null,sound:null,lamp:0,shelf:0,beam:null,startup:false,connected:false,full:false};
// The look's own defaults are in look.js, which joins them on at the start.
const prefs=Object.assign({stay:false,fahrenheit:false,lyrics:true,model:'',slots:['weather','focus','clip','pc']},load('prefs',{}));
const setPref=(k,v)=>{prefs[k]=v;save('prefs',prefs);applyPrefs();draw()};
function applyPrefs(){useLanguage(prefs.language);const look=getComputedStyle(document.documentElement);setTimeout(()=>send('dock_colours',{colours:{'--paper':look.getPropertyValue('--paper').trim(),'--ink':look.getPropertyValue('--ink').trim(),'--accent':look.getPropertyValue('--night').trim()}}),50);send('glass',{on:!!prefs.live});document.documentElement.dataset.live=prefs.live?'on':'';if(!prefs.live)island().classList.remove('lit');document.documentElement.dataset.style=prefs.style;paint();send('stay',{on:prefs.stay});sized=''}

// ---- small pieces
const pad=n=>String(n).padStart(2,'0');
const mmss=s=>{s=Math.max(0,Math.round(s));return s>=3600?`${Math.floor(s/3600)}:${pad(Math.floor(s%3600/60))}:${pad(s%60)}`:`${pad(Math.floor(s/60))}:${pad(s%60)}`};
const hm=s=>s<60?'under 1 min':s>=3600?`${Math.floor(s/3600)}h ${Math.floor(s%3600/60)}m`:`${Math.floor(s/60)}m`;
const dayKey=(d=new Date())=>`${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())}`;
const time=(d=new Date(),zone)=>d.toLocaleTimeString('en-IN',{hour:'numeric',minute:'2-digit',timeZone:zone});
const tile=(title,cls,...kids)=>el('section',{class:'tile '+(cls||'')},title&&el('h2',{},title),...kids);
const grid=(cols,rows,...kids)=>{const g=el('div',{class:'view'},...kids);g.style.gridTemplateColumns=cols;g.style.gridTemplateRows=rows||'minmax(0,1fr)';return g};
const span=(n,cols,rows)=>{if(cols)n.style.gridColumn='span '+cols;if(rows)n.style.gridRow='span '+rows;return n};
const item=(icon,text,side,onclick)=>el('button',{class:'item',onclick},icon&&el('i',{class:'ic'},icon),el('span',{},text),side&&el('small',{},side));
const pill=(text,on,onclick,more={})=>el('button',{class:'pill'+(on?' on':''),onclick,...more},text);
const x=(label,glyph,onclick,on)=>el('button',{class:'x ic'+(on?' on':''),'aria-label':label,title:label,onclick},glyph);
const hint=text=>el('div',{class:'soft'},text);
const meter=(name,percent,text)=>{const b=el('div',{class:'bar'},el('i'));b.firstChild.style.width=Math.max(0,Math.min(100,percent))+'%';return el('div',{},el('div',{class:'between soft'},el('span',{class:'cut'},name),el('span',{},text??Math.round(percent)+'%')),b)};
const bars=(rows)=>{const top=Math.max(1,...rows.map(r=>r[1]));return el('div',{class:'bars'},...rows.map(([name,v,title])=>{const i=el('i');i.style.height=(85*v/top)+'%';return el('div',{title:title||''},i,el('span',{},name))}))};
const field=(placeholder,more={})=>el('input',{class:'field',placeholder,'aria-label':placeholder,...more});
const enter=(placeholder,then,more={})=>field(placeholder,{...more,onkeydown:e=>{if(e.key==='Enter'&&e.target.value.trim()){const v=e.target.value.trim();e.target.value='';e.target.blur();then(v)}}});
const select=(label,options,value,then)=>{const s=el('select',{class:'field','aria-label':label,onchange:e=>then(e.target.value)},...options.map(o=>{const[v,t]=Array.isArray(o)?o:[o,o];return el('option',{value:v},t)}));s.value=value;return s};

// ---- pages
const rooms={};
const ICONS={Home:'\uE80F',Music:'\uE8D6',Stash:'\uE8B7',Time:'\uE823',AI:'\uE945',PC:'\uE7F8',Tools:'\uE90F'};
function addPage(room,name,page){(rooms[room]??={})[name]=page}
let room='Home',page='Today',drawn='',held=false;
const here=()=>rooms[room][page];
function go(r,p){room=r;page=p||shownPages(r)[0]||Object.keys(rooms[r])[0];here().enter?.();draw()}
const ordered=()=>[...prefs.order.filter(n=>rooms[n]),...Object.keys(rooms).filter(n=>!prefs.order.includes(n))];
const shownPages=r=>Object.keys(rooms[r]).filter(p=>!prefs.offPages.includes(r+'/'+p));
let drawnAs=[];
// quiet: the app redrawing by itself, not because you asked.
function draw(quiet){
  if(!rooms[room])return;
  // Lists stay where they were scrolled to.
  const same=drawn===room+page,tops=same?[...document.querySelectorAll('#main .tile, #main pre')].map(t=>t.scrollTop):[];
  drawn=room+page;
  const view=here().draw();
  // Music moves on twice a second. Putting up the whole page again would pull
  // a button from under the pointer, so only the tiles that read differently
  // are swapped.
  const fresh=[...view.children],marks=fresh.map(n=>n.outerHTML+[...n.querySelectorAll('input,select,textarea')].map(i=>i.value).join('\n'));
  const old=$('#main').firstElementChild;
  if(quiet===true&&same&&old?.style.cssText===view.style.cssText&&old.children.length===fresh.length)
    fresh.forEach((n,i)=>{if(marks[i]!==drawnAs[i])old.children[i].replaceWith(n)});
  else $('#main').replaceChildren(view);
  drawnAs=marks;
  document.querySelectorAll('#main .tile, #main pre').forEach((t,i)=>t.scrollTop=tops[i]||0);
  const pages=shownPages(room);
  $('#subs').replaceChildren(...(pages.length>1?pages.map(n=>el('button',{class:n===page?'on':'',onclick:()=>go(room,n)},n)):[]));
  $('#nav').replaceChildren(...ordered().filter(n=>n!=='Look'&&!prefs.offRooms.includes(n)&&shownPages(n).length).map(n=>el('button',{class:n===room?'on':'',onclick:()=>go(n)},el('i',{class:'ic ni','aria-hidden':'true'},ICONS[n]||''),n)));
  here().tick?.();
  document.querySelectorAll('#main .tile').forEach(t=>{const more=()=>t.classList.toggle('more',t.scrollHeight-t.clientHeight-t.scrollTop>4);t.onscroll=more;requestAnimationFrame(more)});
  closed();
}
const typing=()=>document.activeElement?.matches('input,select,textarea');
const redraw=()=>{if(!typing()&&!held)draw(true)};

// ---- the closed island, and what it has to tell
let toast=null;
function tell(text,sound=true){
  toast={text,until:Date.now()+prefs.popupTime*1000};
  if(sound)send('chime');
  const n=$('#note');n.textContent=text;n.classList.add('show');clearTimeout(n.t);n.t=setTimeout(()=>n.classList.remove('show'),prefs.popupTime*1000);
  mood('happy',4000);closed();
}
let moodNow={name:'',until:0},pokes=[];
function mood(name,ms){moodNow={name,until:Date.now()+ms};face()}
function face(){
  const m=Date.now()<moodNow.until?moodNow.name:pc.agents.asks.length?'curious':pc.agents.sessions.some(s=>s.state==='working')||timer.ends?'focused':pc.music?.playing||pc.sound?'happy':'';
  document.querySelectorAll('.moon').forEach(n=>{n.dataset.mood=prefs.pet?m:'';n.style.visibility='visible'});
}
function poke(){
  if(!prefs.pet)return;
  const now=Date.now();pokes=[...pokes.filter(t=>now-t<2500),now];
  mood(pokes.length>5?'dizzy':pokes.length>2?'love':'wink',pokes.length>5?2500:1200);
}
function closed(){
  const h=new Date().getHours();
  $('#hello').textContent=prefs.greeting||(h<5?'Still up?':h<12?'Good morning':h<17?'Good afternoon':h<21?'Good evening':'Good night');
  if(toast&&Date.now()>toast.until)toast=null;
  const playing=pc.music?.playing,line=currentLyric();
  const day=prefs.date==='weekday'?new Date().toLocaleDateString('en',{weekday:'short'}):prefs.date==='day'?new Date().toLocaleDateString('en',{day:'numeric',month:'short'}):'';
  let text=prefs.idle==='clock'?[time(),day,prefs.message].filter(Boolean).join('  ·  '):'',side='',live=false;
  if(toast){text=toast.text;live=true}
  else if(pc.full&&prefs.stay){text=`${time()}  ·  CPU ${pc.cpu}%  RAM ${pc.memory}%`;live=true}
  else if(playing&&line&&prefs.closedLyrics){text=line;live=true}
  else if(playing&&prefs.title){text=pc.music.title+(pc.music.artist?' · '+pc.music.artist:'');live=true}
  else if(pc.agents.sessions.some(s=>s.state==='working')){text=pc.agents.sessions.find(s=>s.state==='working').doing;live=true}
  if(timer.ends){side=mmss(timeLeft());live=true}else if(playing||pc.sound)side='eq';
  $('#line').textContent=text;
  const mark=$('#closed .moon'),cover=playing&&pc.music.art?`url("${pc.music.art}")`:'';
  if(mark.dataset.cover!==cover){mark.dataset.cover=cover;mark.style.backgroundImage=cover;mark.classList.toggle('cover',!!cover)}
  const e=$('#live');if(e.dataset.is!==side){e.dataset.is=side;e.replaceChildren(...(side==='eq'?[0,1,2,3].map(()=>el('i')):[side]))}
  const island=$('#island');
  // A thin line while you work in an app; a message still comes through.
  const slim=!toast&&(prefs.shrink==='apps'?!!pc.inApp:prefs.shrink==='max'&&!!pc.maximised);
  island.classList.toggle('slim',slim);
  island.classList.toggle('live',live);
  island.classList.toggle('busy',live||!!side);
  island.classList.toggle('glow',!slim&&prefs.edge&&(live||!!playing||pc.agents.asks.length>0));
  face();resize();
}

// ---- opening, closing and the window's size
const island=()=>$('#island');
let shut,shrinking,pinned=false,sized='',boxed=[0,0];
const isOpen=()=>island().classList.contains('open');
function size(w,h,flush){
  const top=!flush&&prefs.style==='island'?prefs.gap:0,key=[w,h,top,prefs.zoom,prefs.side].join();
  if(key===sized)return;
  sized=key;clearTimeout(shrinking);
  island().style.marginTop=top+'px';
  document.documentElement.dataset.side=prefs.side;
  const tell=()=>send('size',{w,h,top,zoom:+prefs.zoom,side:prefs.side});
  // A window that is getting smaller waits for the island to finish shrinking,
  // or it would cut the movement off.
  if(w<=boxed[0]&&h<=boxed[1]&&(w<boxed[0]||h<boxed[1]))shrinking=setTimeout(tell,620);else tell();
  boxed=[w,h];
}
function resize(){
  if(isOpen())return;
  const wide=island().classList.contains('live'),line=prefs.style==='line'&&!wide;
  if(island().classList.contains('slim')){island().style.width='';size(162,10,true);return}
  const long=Math.max(360,prefs.closedW);
  island().style.width=line||!wide?'':long+'px';
  size((line?150:wide?long:prefs.closedW)+12,(line?7:prefs.closedH)+6);
}
function openUp(){
  clearTimeout(shut);
  if(isOpen())return;
  island().style.width='';size(prefs.openW+16,prefs.openH+10);
  setTimeout(()=>{island().classList.add('open');here().enter?.();draw()},40);
}
function close(force){
  if(!force&&(pinned||typing()||held||pc.agents.asks.length))return;
  island().classList.remove('open');
  closed();
}
// Open, the window follows the size sliders.
const fit=()=>{if(isOpen())size(prefs.openW+16,prefs.openH+10)};
// Asked for from the tray icon.
window.show=name=>{const[r,p]=name.split('/');if(!rooms[r]?.[p])return;openUp();setTimeout(()=>go(r,p),90)};
window.hotkey=()=>{if(isOpen()){pinned=false;document.activeElement?.blur();close(true)}else{openUp();setTimeout(()=>{if(room==='AI'&&page==='Ask')$('#main input')?.focus()},200)}};
window.dragging=()=>{pinned=true;openUp();if(!(room==='Stash'&&page==='Shelf'))setTimeout(()=>go('Stash','Shelf'),60)};
window.dropped=()=>{pinned=false;go('Stash','Shelf')};

// ---- what the app says twice a second
let alerts=0,shown=false,asks='';
window.update=next=>{
  const before=pc;pc=next;
  if(next.show&&!shown){shown=true;pinned=true;openUp();setTimeout(()=>go(...next.show.split('/')),100)}
  if(pc.agents.alerts>alerts){
    alerts=pc.agents.alerts;
    if(pc.agents.alert==='done')tell('Claude Code finished');
    else if(!pc.agents.asks.length)tell('Claude Code needs you');
  }
  const ids=pc.agents.asks.map(a=>a.id).join();
  if(ids!==asks){asks=ids;if(ids){send('chime');openUp();setTimeout(()=>go('AI','Code'),80)}}
  if(before.music?.title!==pc.music?.title)musicChanged();
  // A small word for what was just switched; never while the island is open.
  if(before.today&&!isOpen()){
    const changed=k=>before[k]!=null&&pc[k]!=null&&before[k]!==pc[k];
    if(prefs.popMute&&changed('muted'))tell(pc.muted?'Sound muted':'Sound on',false);
    else if(prefs.popMute&&changed('micMuted'))tell(pc.micMuted?'Microphone muted':'Microphone on',false);
    else if(prefs.popVolume&&changed('volume'))tell('Volume '+pc.volume+'%',false);
    else if(prefs.popCaps&&changed('caps'))tell(pc.caps?'Caps Lock on':'Caps Lock off',false);
    else if(prefs.popPower&&changed('charging'))tell(pc.charging?'Charging':'On battery',false);
  }
  const moved=(here()?.watch||[]).some(k=>JSON.stringify(next[k])!==JSON.stringify(before[k]));
  if(moved&&isOpen())redraw();
};

let minute='';
function beat(){
  everyBeat.forEach(f=>f());
  if(isOpen())here().tick?.();
  if(time()!==minute){minute=time();if(isOpen()&&!here().still)redraw()}
  closed();
}
const everyBeat=[];
function start(){
  const box=island();
  let rest;
  box.onmouseenter=()=>{clearTimeout(shut);if(prefs.openOn==='hover')rest=setTimeout(openUp,box.classList.contains('slim')?Math.max(180,prefs.hoverDelay):prefs.hoverDelay)};
  addEventListener('mousemove',e=>{if(!prefs.follow)return;document.querySelectorAll('.moon').forEach(n=>{const r=n.getBoundingClientRect();if(!r.width)return;const dx=e.clientX-r.x-r.width/2,dy=e.clientY-r.y-r.height/2,far=Math.hypot(dx,dy)||1;n.style.setProperty('--look',`${2*dx/far}px ${1.5*dy/far}px`)})});
  box.onclick=e=>{if(e.target.closest('.moon'))poke();if(!isOpen()&&prefs.openOn!=='shortcut')openUp()};
  box.onmouseleave=()=>{clearTimeout(rest);shut=setTimeout(()=>close(),prefs.closeDelay)};
  addEventListener('mousedown',e=>{held=true;if(e.target.closest('input,textarea,select'))send('focus')});
  addEventListener('mouseup',()=>held=false);
  addEventListener('keydown',e=>{if(e.key==='Escape'){document.activeElement?.blur();pinned=false;close(true)}});
  addEventListener('blur',()=>{held=false;setTimeout(()=>{if(document.hasFocus())return;document.activeElement?.blur();if(!box.matches(':hover'))close()},150)});
  for(const[k,v]of Object.entries(DEFAULTS))if(prefs[k]===undefined)prefs[k]=structuredClone(v);
  if(!load('crisp',false)){
    if(prefs.zoom<1)prefs.zoom=1;
    save('prefs',prefs);save('crisp',true);
  }
  if(!load('ios',false)){
    Object.assign(prefs,{accent:'',edgeColor:'',corners:'round',style:'island',edge:false,
      closedW:230,closedH:37,radiusClosed:22,radiusOpen:42,gap:8});
    save('prefs',prefs);save('ios',true);
  }
  if(!load('clearer',false)){prefs.tint=10;prefs.frost=6;save('prefs',prefs);save('clearer',true)}
  startGlass();applyPrefs();draw();setInterval(beat,500);
}

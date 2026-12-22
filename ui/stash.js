// Clipboard, notes, to-dos, links, the file shelf and phone transfer.

const isLink=t=>/^https?:\/\/\S+$/i.test(t.trim());
let find='',kind='All';
function clipRows(){
  const rows=pc.clips.filter(c=>(kind==='All'||(kind==='Pictures'?!!c.image:kind==='Links'?!c.image&&isLink(c.text):!c.image&&!isLink(c.text)))&&c.text.toLowerCase().includes(find.toLowerCase()));
  return rows.length?rows.map(c=>el('div',{class:'line'},
    el('button',{class:'item grow',title:'Click to copy',onclick:()=>{send('clip_copy',{clip:c.id});tell('Copied',false)}},c.image?el('img',{src:c.image,alt:''}):el('i',{class:'ic'},isLink(c.text)?'\uE71B':'\uE8C8'),el('span',{},c.text)),
    !c.image&&isLink(c.text)&&x('Open link','\uE8A7',()=>send('open',{url:c.text.trim()})),
    x(c.pinned?'Unpin':'Pin','\uE718',()=>send('clip_pin',{clip:c.id}),c.pinned),
    x('Remove','\uE711',()=>send('clip_remove',{clip:c.id})))):[hint(pc.clips.length?'Nothing matches.':'Nothing copied yet.')];
}
addPage('Stash','Clipboard',{watch:['clips'],draw(){
  const list=el('div',{class:'list'},clipRows());
  return grid('1fr',null,tile(null,'col',
    el('div',{class:'line'},field('Search what you copied',{value:find,oninput:e=>{find=e.target.value;list.replaceChildren(...clipRows())}}),...['All','Text','Links','Pictures'].map(k=>pill(k,kind===k,()=>{kind=k;draw()})),pill('Clear',false,()=>send('clip_clear'))),
    list,hint('Pinned text is kept. Everything else is forgotten when you quit.')));
}});

// ---- notes
let notes=load('book',null)||load('notes',[]).map(text=>({text}));let note=0;
if(!notes.length)notes=[{text:''}];
addPage('Stash','Notes',{still:true,draw(){
  note=Math.min(note,notes.length-1);
  const titles=el('div',{class:'list'},notes.map((n,i)=>el('button',{class:'item',onclick:()=>{note=i;draw()},style:i===note?'outline:2px solid var(--night)':null},el('span',{},n.text.split('\n')[0]||'Empty note'))));
  return grid('180px 1fr',null,tile('Notes','col',pill('+ New note',true,()=>{notes.unshift({text:''});note=0;draw()}),titles),
    tile(null,'peach col',el('textarea',{class:'field fill','aria-label':'Note',placeholder:'Write here. It saves as you type.',value:notes[note].text,oninput:e=>{notes[note].text=e.target.value;save('book',notes);titles.children[note].firstChild.textContent=e.target.value.split('\n')[0]||'Empty note'}}),
      el('div',{class:'row'},pill('Copy',false,()=>send('copy',{text:notes[note].text})),pill('Delete note',false,e=>{if(notes[note].text&&e.target.dataset.sure!=='1'){e.target.dataset.sure='1';e.target.textContent='Tap again to delete';return}notes.splice(note,1);if(!notes.length)notes=[{text:''}];save('book',notes);draw()}))));
}});

// ---- to-do
let todos=load('todos',[]);
const keepTodos=()=>{save('todos',todos);draw()};
addPage('Stash','To do',{draw(){
  const due=field('Remind at',{type:'datetime-local'});due.style.width='200px';
  const sorted=[...todos].sort((a,b)=>a.done-b.done||(a.due||'9').localeCompare(b.due||'9'));
  return grid('1fr',null,tile(null,'col',
    el('div',{class:'line'},enter('Something to do, then Enter',text=>{todos.push({text,due:due.value,done:false});keepTodos()}),due),
    el('div',{class:'list'},sorted.length?sorted.map(t=>el('div',{class:'line'},el('button',{class:'item grow'+(t.done?' done':''),onclick:()=>{t.done=!t.done;keepTodos()}},el('i',{class:'ic'},t.done?'\uE73A':'\uE739'),el('span',{},t.text),t.due&&el('small',{},new Date(t.due).toLocaleString('en-IN',{day:'numeric',month:'short',hour:'numeric',minute:'2-digit'}))),x('Remove','\uE711',()=>{todos.splice(todos.indexOf(t),1);keepTodos()}))):hint('Nothing to do. Add a time to get a reminder.'))));
}});

// ---- links
let links=load('links',[]);
const address=l=>/^https?:\/\//i.test(l)?l:'https://'+l;
const addLink=l=>{if(!links.includes(l))links.unshift(l);save('links',links);draw()};
const engines={Google:'https://www.google.com/search?q=',YouTube:'https://www.youtube.com/results?search_query=',GitHub:'https://github.com/search?q=','Stack Overflow':'https://stackoverflow.com/search?q='};
let engine='Google';
addPage('Stash','Links',{watch:['clips'],draw(){
  const copied=pc.clips.find(c=>!c.image&&isLink(c.text))?.text.trim();
  return grid('1.4fr 1fr',null,
    tile('Saved links','col',enter('Paste a link and press Enter',addLink),copied&&!links.includes(copied)&&item('\uE710','Save the copied link: '+copied,null,()=>addLink(copied)),
      el('div',{class:'list'},links.map((l,i)=>el('div',{class:'line'},el('button',{class:'item grow',onclick:()=>send('open',{url:address(l)})},el('i',{class:'ic'},'\uE71B'),el('span',{},l)),x('Copy','\uE8C8',()=>send('copy',{text:address(l)})),x('Remove','\uE711',()=>{links.splice(i,1);save('links',links);draw()}))))),
    tile('Search the web','sky col',el('div',{class:'row'},Object.keys(engines).map(n=>pill(n,engine===n,()=>{engine=n;draw()}))),enter('Search '+engine+', then Enter',q=>send('open',{url:engines[engine]+encodeURIComponent(q)}))));
}});

// ---- file shelf
function dragOut(node,index){
  node.onmousedown=e=>{if(e.button)return;const from=[e.clientX,e.clientY];
    const move=m=>{if(Math.hypot(m.clientX-from[0],m.clientY-from[1])>6){stop();held=false;send('shelf_drag',index==null?{}:{index})}};
    const stop=()=>{removeEventListener('mousemove',move);removeEventListener('mouseup',stop)};
    addEventListener('mousemove',move);addEventListener('mouseup',stop)};
  return node;
}
addPage('Stash','Shelf',{watch:['files','shelf'],draw(){
  return grid('1fr',null,tile(null,'col',
    el('div',{class:'row'},[0,1,2].map(i=>pill('Shelf '+(i+1),pc.shelf===i,()=>{send('shelf',{shelf:i})})),el('span',{class:'grow'}),pc.files.length>1&&dragOut(pill('Drag all out',true),null),pc.files.length&&pill('Empty shelf',false,()=>send('shelf_clear'))),
    el('div',{class:'list'},pc.files.length?pc.files.map((f,index)=>el('div',{class:'line'},dragOut(el('button',{class:'item grow',title:f.path},el('i',{class:'ic'},'\uE7C3'),el('span',{},f.name),el('small',{},f.gone?'moved or deleted':'drag out')),index),x('Open','\uE8A7',()=>send('shelf_open',{index})),x('Remove from shelf','\uE711',()=>send('shelf_remove',{index})))):[el('div',{class:'mid'},'Drop files onto the island'),hint('They wait here. Drag them out when you need them. Removing one does not delete the file.')])));
}});

// ---- phone and PC
let beamNote='';
addPage('Stash','Drop',{watch:['beam'],draw(){
  const b=pc.beam;
  if(!b)return grid('1fr',null,tile('Phone and PC','sky col',el('div',{class:'mid'},'Send files by scanning a code'),el('div',{},'Your phone and this PC must be on the same Wi-Fi. Files from the phone land in Downloads\\Nivi. The phone can also take what is on your shelves.'),el('div',{},pill('Start',true,async()=>{beamNote='';try{await call('beam_start')}catch(e){beamNote=e.message;draw()}})),hint(beamNote||'Windows may ask to allow Nivi on private networks. It stops by itself after 10 minutes. The connection is not encrypted, so use it on your own network.')));
  const code=el('div',{class:'qr'});code.innerHTML=b.qr;
  return grid('220px 1fr',null,tile(null,'',code),
    tile('Scan with your phone','mint col',el('div',{},'PIN'),el('span',{class:'huge'},b.pin),el('div',{class:'soft cut'},b.url),el('div',{class:'row'},pill('Stop',true,()=>send('beam_stop')),pill('Copy address',false,()=>send('copy',{text:b.url}))),el('div',{class:'list'},b.received.map(n=>item('\uE73E',n,'received')))));
}});

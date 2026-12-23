// Search, assistants, quick switches, the task manager and drives.

// ---- search: apps, Windows' settings, files and sums
const SETTINGS=[['Display','ms-settings:display'],['Sound','ms-settings:sound'],['Wi-Fi','ms-settings:network-wifi'],['Bluetooth','ms-settings:bluetooth'],['Night light','ms-settings:nightlight'],['Battery and power','ms-settings:powersleep'],['Storage','ms-settings:storagesense'],['Installed apps','ms-settings:appsfeatures'],['Default apps','ms-settings:defaultapps'],['Notifications','ms-settings:notifications'],['Personalisation','ms-settings:personalization'],['Background','ms-settings:personalization-background'],['Taskbar','ms-settings:taskbar'],['Date and time','ms-settings:dateandtime'],['Windows Update','ms-settings:windowsupdate'],['Mouse','ms-settings:mousetouchpad'],['Keyboard language','ms-settings:regionlanguage'],['Accessibility','ms-settings:easeofaccess'],['Privacy','ms-settings:privacy'],['About this PC','ms-settings:about']];
let query='',found={apps:[],files:[]},asking=0;
async function search(){
  const mine=++asking;
  try{const r=await call('search',{words:query});if(mine===asking){found=r;results()}}catch(e){}
}
function results(){
  const box=$('#found');if(!box)return;
  const q=query.toLowerCase(),rows=[];
  try{if(/^[\d\s.+\-*\/^()%,]+$/.test(query)&&/\d\s*[+\-*\/^%]/.test(query)){const v=String(sum(query));rows.push(item('\uE8EF','= '+v,'copy',()=>{send('copy',{text:v});tell('Copied',false)}))}}catch{}
  rows.push(...found.apps.map(a=>item('\uE737',a.name,'app',()=>{send('launch',{at:a.at});close(true)})));
  if(q)rows.push(...SETTINGS.filter(([n])=>n.toLowerCase().includes(q)).slice(0,4).map(([n,u])=>item('\uE713',n,'setting',()=>{send('settings',{page:u});close(true)})));
  rows.push(...found.files.map(f=>item('\uE8A5',f.name,'file',()=>{send('launch',{at:f.at});close(true)})));
  if(q)rows.push(item('\uE774','Search the web for “'+query+'”','browser',()=>send('open',{url:'https://www.google.com/search?q='+encodeURIComponent(query)})));
  box.replaceChildren(...(rows.length?rows:[hint('Type the name of an app, a setting or a file, or a sum.')]));
}
addPage('Home','Search',{still:true,enter(){send('focus');search();setTimeout(()=>$('#query')?.focus(),80)},draw(){
  const input=field('Search apps, settings and files',{id:'query',value:query,oninput:e=>{query=e.target.value;results();search()},onkeydown:e=>{if(e.key==='Enter')$('#found button')?.click()}});
  setTimeout(results);
  return grid('1fr',null,tile(null,'col',input,el('div',{class:'list fill',id:'found',style:'overflow:auto'})));
}});

// ---- assistants, one click away in the browser
const ASSISTANTS=[['Claude','https://claude.ai/new'],['ChatGPT','https://chatgpt.com/'],['Gemini','https://gemini.google.com/app'],['Copilot','https://copilot.microsoft.com/'],['Perplexity','https://www.perplexity.ai/'],['DeepSeek','https://chat.deepseek.com/'],['Grok','https://grok.com/'],['Mistral','https://chat.mistral.ai/']];
addPage('AI','Assistants',{draw(){
  const own=prefs.assistants||[],colours=['peach','lilac','mint','rose','sky'];
  return grid('repeat(5,1fr)','repeat(2,minmax(0,1fr)) 30px',
    ...[...ASSISTANTS,...own].slice(0,10).map(([name,url],i)=>el('button',{class:'sound '+colours[i%5],onclick:()=>{send('open',{url});close(true)}},el('b',{},name))),
    span(el('div',{class:'line'},enter('Add your own: Name https://address, then Enter',v=>{const m=v.match(/^(.+?)\s+(https:\/\/\S+)$/);if(m)setPref('assistants',[...own,[m[1],m[2]]]);else tell('Write a name, a space, then the https:// address.',false)}),own.length?pill('Remove last',false,()=>setPref('assistants',own.slice(0,-1))):null),5));
}});

// ---- quick switches
let switches={radios:[],brightness:null},switchNote='';
async function readSwitches(){try{switches=await call('switches');switchNote=''}catch(e){switchNote=e.message}redraw()}
const flip=(name,state,onclick,icon)=>el('button',{class:'sound '+(state?'on':'sky'),onclick},el('i',{class:'ic'},icon),el('b',{},name),el('span',{class:'soft'},state==null?'Open':state?'On':'Off'));
const openSettings=page=>()=>{send('settings',{page});close(true)};
addPage('PC','Quick',{watch:['muted','micMuted','lamp','volume'],enter:readSwitches,draw(){
  return grid('repeat(4,1fr)','repeat(2,minmax(0,1fr)) 28px 28px',
    ...switches.radios.slice(0,2).map(r=>flip(r.name,r.on,async()=>{try{await call('radio',{name:r.name,on:!r.on})}catch(e){tell(e.message,false)}readSwitches()},/blue/i.test(r.name)?'\uE702':'\uE701')),
    flip('Sound muted',!!pc.muted,()=>send('mute',{on:!pc.muted}),'\uE74F'),
    flip('Mic muted',!!pc.micMuted,()=>send('mute',{mic:true,on:!pc.micMuted}),'\uE720'),
    flip('Night lamp',pc.lamp>0,()=>send('lamp',{level:pc.lamp?0:2}),'\uE708'),
    flip('Screenshot',null,()=>{close(true);send('screenshot')},'\uE722'),
    flip('Night light',null,openSettings('ms-settings:nightlight'),'\uE706'),
    flip('Project',null,openSettings('ms-settings:project'),'\uE7F4'),
    span(el('div',{class:'line'},el('b',{style:'width:80px'},'Volume'),el('input',{type:'range',min:0,max:100,value:pc.volume??50,'aria-label':'Volume',oninput:e=>send('volume',{level:+e.target.value})})),4),
    span(switches.brightness==null?hint(switchNote||'Brightness can be set on laptop screens.'):el('div',{class:'line'},el('b',{style:'width:80px'},'Brightness'),el('input',{type:'range',min:0,max:100,value:switches.brightness,'aria-label':'Brightness',onchange:e=>{switches.brightness=+e.target.value;send('brightness',{level:+e.target.value})}})),4));
}});

// ---- task manager
let tasks=[],taskSort='cpu',taskAt=0,sure='';
async function readTasks(){taskAt=Date.now();try{tasks=await call('tasks',{memory:taskSort==='memory'})}catch{}if(!held)redraw()}
addPage('PC','Tasks',{enter:readTasks,tick(){if(Date.now()-taskAt>4000)readTasks()},draw(){
  return grid('1fr',null,tile(null,'col',
    el('div',{class:'between'},el('b',{},`CPU ${pc.cpu}%  ·  RAM ${pc.memory}%`),el('div',{class:'row'},pill('By CPU',taskSort==='cpu',()=>{taskSort='cpu';readTasks()}),pill('By memory',taskSort==='memory',()=>{taskSort='memory';readTasks()}))),
    el('div',{class:'list'},tasks.length?tasks.map(t=>el('div',{class:'item'},el('span',{},t.name),el('small',{},t.cpu.toFixed(1)+'%'),el('small',{style:'width:70px;text-align:right'},t.memory+' MB'),
      t.kept?el('span',{style:'flex:none;width:58px'}):pill(sure===t.name?'Sure?':'End',sure===t.name,async()=>{if(sure!==t.name){sure=t.name;draw();setTimeout(()=>{sure='';redraw()},3000);return}sure='';try{await call('end_task',{name:t.name})}catch(e){tell(e.message,false)}readTasks()},{style:'width:58px'}))):hint('Looking...'))));
}});

// ---- drives
let drives=[];
async function readDrives(){try{drives=await call('drives')}catch{}redraw()}
addPage('PC','Drives',{enter:readDrives,draw(){
  if(!drives.length)return grid('1fr',null,tile('Drives','col',hint('Looking for your drives…')));
    return grid('repeat(3,1fr)','repeat(2,minmax(0,1fr))',...drives.slice(0,6).map((d,i)=>el('button',{class:'tile col '+['mint','peach','lilac'][i%3],onclick:()=>{send('drive',{letter:d.letter});close(true)}},el('h2',{},'Drive '+d.letter),el('span',{class:'huge'},d.free+' GB'),meter('free of '+d.total+' GB',100-100*d.free/d.total,''))));
}});

// ---- reminders written the way they are said: "call mum tomorrow 6pm"
function understand(text,day){
  const now=new Date();let date=new Date(day+'T00:00'),at='',rest=' '+text+' ',m;
  const take=found=>rest=rest.replace(found,' ');
  if(m=rest.match(/\sin (\d+)\s*(min|mins|minutes?|h|hr|hrs|hours?)(?=\s)/i)){const t=new Date(now.getTime()+m[1]*(m[2][0].toLowerCase()==='h'?3600000:60000));take(m[0]);return{name:rest.trim()||text,date:dayKey(t),time:pad(t.getHours())+':'+pad(t.getMinutes())}}
  if(m=rest.match(/\s(today|tomorrow)(?=\s)/i)){date=new Date();if(m[1].toLowerCase()==='tomorrow')date.setDate(date.getDate()+1);take(m[0])}
  else if(m=rest.match(/\s(sunday|monday|tuesday|wednesday|thursday|friday|saturday)(?=\s)/i)){const want=['sunday','monday','tuesday','wednesday','thursday','friday','saturday'].indexOf(m[1].toLowerCase());date=new Date();date.setDate(date.getDate()+((want-date.getDay()+7)%7||7));take(m[0])}
  if(m=rest.match(/\s(?:at )?(\d{1,2})(?::(\d\d))?\s*(am|pm)(?=\s)/i)){const h=m[1]%12+(m[3].toLowerCase()==='pm'?12:0);if(m[1]<=12){at=pad(h)+':'+(m[2]||'00');take(m[0])}}
  else if(m=rest.match(/\s(?:at )?([01]?\d|2[0-3]):([0-5]\d)(?=\s)/)){at=pad(m[1])+':'+m[2];take(m[0])}
  return{name:rest.trim().replace(/\s+/g,' ')||text,date:dayKey(date),time:at};
}

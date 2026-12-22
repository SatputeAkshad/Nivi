// Ask, translate, Claude Code, units and sums, pictures, banner, business
// numbers and settings.

// ---- ask and translate (needs the user's own key)
const ASK='You answer in a small panel at the top of the user\'s screen. Be brief and direct, in plain text without markdown.';
let answer={text:'',busy:false},withScreen=false,question='';
async function ask(q,system,screen,into){
  into.busy=true;into.text=screen?'Looking at your screen...':'Thinking...';draw();
  try{const r=await call('ask',{question:q,system,screen,model:prefs.model});into.text=r.text}catch(e){into.text=e.message}
  into.busy=false;redraw();
}
async function readScreen(then){
  tell('Drag over the words on your screen',false);pinned=false;close(true);
  try{const r=await call('screen_text');send('copy',{text:r.text});tell('Text copied');then(r.text)}catch(e){tell(e.message)}
}
const needsKey=()=>!pc.keys.includes('ai')&&el('div',{class:'row'},hint('Needs your own Claude or Gemini API key.'),pill('Add key',true,()=>go('Tools','Settings')));
addPage('AI','Ask',{draw(){
  const q=field('Ask anything, then Enter',{value:question,oninput:e=>question=e.target.value,onkeydown:e=>{if(e.key==='Enter'&&question.trim()&&!answer.busy){e.target.blur();ask(question,ASK,withScreen,answer)}}});
  return grid('1fr',null,tile(null,'col',needsKey(),
    el('div',{class:'line'},q,pill('Include my screen',withScreen,()=>{withScreen=!withScreen;draw()}),pill('Copy text from screen',false,()=>readScreen(t=>{question=t.replace(/\s+/g,' ').slice(0,500)}))),
    el('div',{class:'answer'},answer.text),
    answer.text&&!answer.busy&&el('div',{},pill('Copy answer',false,()=>send('copy',{text:answer.text}))),
    !answer.text&&hint('Ctrl + Alt + Space opens the island from anywhere. Your question (and the screen picture, if chosen) goes to the service your key belongs to.')));
}});

let translation={text:'',busy:false},source='',target=load('target','English'),earlier=[];
addPage('AI','Translate',{draw(){
  const from=el('textarea',{class:'field fill','aria-label':'Text to translate',placeholder:'Type or paste. The language is detected.',value:source,oninput:e=>source=e.target.value});
  const run=()=>{if(source.trim()&&!translation.busy){if(translation.text)earlier.push(translation.text);ask(source,`Translate the user's text into ${target}. Reply with the translation only.`,false,translation)}};
  return grid('1fr 1fr',null,
    tile('From','col',needsKey(),from,el('div',{class:'row'},pill('Translate',true,run),pill('Paste last copy',false,()=>{source=pc.clips.find(c=>!c.image)?.text||'';draw()}),pill('From screen',false,()=>readScreen(t=>{source=t})))),
    tile('To','mint col',select('Language',['English','Hindi','Marathi','Bengali','Tamil','Telugu','Gujarati','Kannada','Urdu','Spanish','French','German','Japanese','Korean','Chinese','Arabic','Indonesian','Portuguese','Russian','Dutch'],target,v=>{target=v;save('target',v)}),el('div',{class:'answer fill'},translation.text),el('div',{class:'row'},pill('Copy',false,()=>send('copy',{text:translation.text})),earlier.length&&pill('Back',false,()=>{translation.text=earlier.pop();draw()}))));
}});

// ---- Claude Code, live
let allowFor=0,allowFrom=0,connectNote='';
addPage('AI','Code',{watch:['agents','connected'],draw(){
  const a=pc.agents.asks[0];
  if(a){
    // A moment before Allow works, so a click already on its way does not count.
    if(allowFor!==a.id){allowFor=a.id;allowFrom=Date.now()+900;setTimeout(()=>{const b=$('#allow');if(b)b.disabled=false},900)}
    const allow=pill('Allow',true,()=>send('agent_answer',{ask:a.id,allow:true}),{id:'allow',disabled:Date.now()<allowFrom});
    return grid('1fr',null,tile(`${a.project} wants to use ${a.tool}`,'peach col',el('pre',{class:'answer fill'},a.detail),el('div',{class:'row'},allow,pill('Deny',false,()=>send('agent_answer',{ask:a.id,allow:false})),hint('Or answer in Claude Code.'))));
  }
  if(!pc.connected)return grid('1fr',null,tile('Claude Code in your island','lilac col',el('div',{},'See what Claude Code is doing, get told when it finishes, and allow or deny its requests from here.'),el('div',{},'Connecting adds hooks to your Claude Code settings file (.claude\\settings.json). A backup of the file is kept, and you can disconnect here at any time.'),el('div',{},pill('Connect Claude Code',true,async()=>{try{await call('agent_connect',{on:true});connectNote='Connected. Start a new Claude Code session.'}catch(e){connectNote=e.message}draw()})),hint(connectNote)));
  const s=pc.agents.sessions;
  return grid('1fr',null,tile('Claude Code','col',s.length?s.map(s=>el('div',{class:'tile '+(s.state==='done'?'mint':s.state==='waiting'?'peach':'sky')},el('h2',{},s.project||'Session',el('span',{},s.state)),el('div',{class:'cut'},s.doing),s.said&&el('div',{class:'soft answer'},s.said))):el('div',{class:'mid'},'Quiet right now'),
    el('div',{class:'row'},pill('Disconnect',false,async()=>{try{await call('agent_connect',{on:false})}catch(e){connectNote=e.message}draw()}),hint(connectNote||'New sessions appear once they do something.'))));
}});

// ---- how much Claude Code and Codex were used
let used=null,usedAt=0,usedNote='';
async function countUsage(){
  if(Date.now()-usedAt<120000)return;usedAt=Date.now();usedNote='Reading the logs...';
  try{used=await call('usage');usedNote=''}catch(e){usedNote=e.message}
  redraw();
}
const short=n=>n>=1e9?(n/1e9).toFixed(1)+'B':n>=1e6?(n/1e6).toFixed(1)+'M':n>=1e3?(n/1e3).toFixed(1)+'k':String(n);
addPage('AI','Usage',{enter:countUsage,draw(){
  const days=used?.days||[],key=ago=>new Date(Date.now()-ago*864e5).toISOString().slice(0,10),on=d=>days.find(x=>x.day===d);
  const today=on(key(0));let streak=0;while(on(key(streak+(today?0:1))))streak++;
  const sum=f=>days.reduce((n,d)=>n+d[f],0);
  return grid('1fr 1fr 1fr','minmax(0,1fr) 130px',
    tile('Today','lilac col',el('span',{class:'huge'},short(today?.tokens||0)),el('div',{},'tokens · '+(today?.messages||0)+' replies')),
    tile('Last 30 days','mint col',el('span',{class:'huge'},short(sum('tokens'))),el('div',{},'about $'+sum('dollars').toFixed(2)+' at API prices')),
    tile('Streak','peach col',el('span',{class:'huge'},streak),el('div',{},streak===1?'day':'days'),used?.codex>0&&el('div',{class:'soft'},'Codex: '+short(used.codex)+' tokens')),
    span(tile(usedNote||'Tokens a day (Claude Code, dates in UTC)','',bars([...Array(14)].map((_,i)=>{const d=on(key(13-i));return[key(13-i).slice(8),d?.tokens||0,d?short(d.tokens):'none']}))),3));
}});

// ---- system
const history={cpu:[],memory:[]};let sampled=0;
everyBeat.push(()=>{if(Date.now()-sampled<2000)return;sampled=Date.now();for(const k of['cpu','memory']){history[k].push(pc[k]);if(history[k].length>30)history[k].shift()}});
const trace=k=>{const d=el('div',{class:'bars'},history[k].map(v=>{const i=el('i');i.style.height=v+'%';return el('div',{title:v+'%'},i)}));d.style.gap='2px';return d};
addPage('PC','System',{watch:['cpu','memory','disk','battery','network','volume'],draw(){
  return grid('1fr 1fr 1fr','minmax(0,1fr) 108px',
    tile('Processor','lilac col',el('span',{class:'huge'},pc.cpu+'%'),trace('cpu')),
    tile('Memory','mint col',el('span',{class:'huge'},pc.memory+'%'),trace('memory')),
    tile('Disk C','peach col',el('span',{class:'huge'},pc.disk+'%'),meter('Free',100-pc.disk,pc.free+' GB')),
    tile('Network','sky',el('div',{class:'mid cut'},pc.network||'Offline')),
    tile('Battery','',el('span',{class:'huge'},pc.battery==null?'--':pc.battery+'%')),
    tile('Volume · '+(pc.volume??'--')+'%','',el('input',{type:'range',min:0,max:100,value:pc.volume??50,'aria-label':'Volume',oninput:e=>send('volume',{level:+e.target.value})})));
}});

// ---- units, money and sums
const kinds={Length:{m:1,km:1000,cm:.01,mm:.001,ft:.3048,in:.0254,mi:1609.344,yd:.9144},Weight:{kg:1,g:.001,mg:1e-6,lb:.45359237,oz:.028349523,tonne:1000},Temperature:{'°C':1,'°F':1,K:1},Data:{KB:1,MB:1024,GB:1048576,TB:1073741824},Volume:{L:1,mL:.001,gal:3.785411784,cup:.24,'fl oz':.0295735},Speed:{'km/h':1,mph:1.609344,'m/s':3.6,knot:1.852},Time:{s:1,min:60,hour:3600,day:86400,week:604800},Area:{'m²':1,'km²':1e6,'ft²':.09290304,acre:4046.8564224,hectare:1e4},Currency:{USD:1,INR:1,EUR:1,GBP:1,JPY:1,AUD:1,CAD:1,CHF:1,CNY:1,SGD:1,IDR:1}};
let unit=load('unit',{kind:'Length',from:'km',to:'mi',amount:1}),converted=load('converted',[]),rates={};
async function convert(n,from,to,kind){
  if(kind==='Temperature'){const c=from==='°F'?(n-32)/1.8:from==='K'?n-273.15:n;return to==='°F'?c*1.8+32:to==='K'?c+273.15:c}
  if(kind!=='Currency')return n*kinds[kind][from]/kinds[kind][to];
  if(from===to)return n;
  rates[from]??=(await(await fetch('https://api.frankfurter.app/latest?from='+from)).json()).rates;
  return n*rates[from][to];
}
// Sums: + - * / % ^ and brackets, worked out without running the text as code.
function sum(text){
  const t=text.replace(/\s|,/g,'').match(/\d+(\.\d+)?|\.\d+|[-+*/%^()]|./g)||[];let i=0;
  const atom=()=>{const c=t[i++];if(c==='-')return-atom();if(c==='('){const v=add();if(t[i++]!==')')throw 0;return v}const n=Number(c);if(c===undefined||Number.isNaN(n))throw 0;return n};
  const power=()=>{let v=atom();if(t[i]==='^'){i++;v=v**power()}return v};
  const times=()=>{let v=power();while('*/%'.includes(t[i]||' ')){const o=t[i++],b=power();v=o==='*'?v*b:o==='/'?v/b:v%b}return v};
  const add=()=>{let v=times();while('+-'.includes(t[i]||' ')){const o=t[i++],b=times();v=o==='+'?v+b:v-b}return v};
  const v=add();if(i<t.length||!Number.isFinite(v))throw 0;return +v.toPrecision(12);
}
let sumText='';
addPage('Tools','Units',{draw(){
  const out=el('div',{class:'mid'});
  const show=async()=>{try{const v=await convert(+unit.amount,unit.from,unit.to,unit.kind);out.textContent=`${+v.toPrecision(7)} ${unit.to}`}catch{out.textContent='Rates could not be reached.'}};
  const keep=()=>{save('unit',unit);show()};
  const names=Object.keys(kinds[unit.kind]);show();
  const total=el('div',{class:'huge'});
  const work=()=>{try{const m=sumText.trim().match(/^([\d.]+)\s*([a-z]{3})\s+(?:to|in)\s+([a-z]{3})$/i);if(m){const[,n,a,b]=m.map(s=>s.toUpperCase());convert(+n,a,b,'Currency').then(v=>total.textContent=Number.isFinite(v)?v.toFixed(2)+' '+b:'?').catch(()=>total.textContent='?')}else total.textContent=sumText?String(sum(sumText)):''}catch{total.textContent='…'}};
  work();
  return grid('1.3fr 1fr',null,
    tile('Convert','mint col',select('Kind',Object.keys(kinds),unit.kind,v=>{const n=Object.keys(kinds[v]);unit={kind:v,from:n[0],to:n[1],amount:unit.amount};save('unit',unit);draw()}),
      el('div',{class:'line'},field('Amount',{type:'number',value:unit.amount,oninput:e=>{unit.amount=e.target.value;keep()}}),select('From',names,unit.from,v=>{unit.from=v;keep()}),x('Swap','\uE8AB',()=>{[unit.from,unit.to]=[unit.to,unit.from];save('unit',unit);draw()}),select('To',names,unit.to,v=>{unit.to=v;keep()})),out,
      el('div',{},pill('Keep this',false,()=>{converted=[`${unit.amount} ${unit.from} = ${out.textContent}`,...converted].slice(0,4);save('converted',converted);draw()})),converted.map(c=>item(null,c,'copy',()=>send('copy',{text:c}))),unit.kind==='Currency'&&hint('Rates from frankfurter.app.')),
    tile('Quick sums','peach col',field('12*(4+1)  or  100 usd to inr',{value:sumText,oninput:e=>{sumText=e.target.value;work()}}),total,el('div',{},pill('Copy result',false,()=>send('copy',{text:total.textContent})))));
}});

// ---- pictures
let pictureAs='png',pictureNote='',pictureMax=0;
const bytesOf=url=>atob(url.slice(url.indexOf(',')+1));
// One picture on one page.
function pdf(jpeg,w,h){
  const content=`q ${w} 0 0 ${h} 0 0 cm /I Do Q`;
  const parts=['<</Type/Catalog/Pages 2 0 R>>','<</Type/Pages/Kids[3 0 R]/Count 1>>',`<</Type/Page/Parent 2 0 R/MediaBox[0 0 ${w} ${h}]/Resources<</XObject<</I 4 0 R>>>>/Contents 5 0 R>>`,`<</Type/XObject/Subtype/Image/Width ${w}/Height ${h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length ${jpeg.length}>>stream\n${jpeg}\nendstream`,`<</Length ${content.length}>>stream\n${content}\nendstream`];
  let out='%PDF-1.4\n';const at=parts.map((p,i)=>{const here=out.length;out+=`${i+1} 0 obj\n${p}\nendobj\n`;return here});
  const xref=out.length;
  out+=`xref\n0 ${parts.length+1}\n0000000000 65535 f \n${at.map(n=>String(n).padStart(10,'0')+' 00000 n \n').join('')}trailer\n<</Size ${parts.length+1}/Root 1 0 R>>\nstartxref\n${xref}\n%%EOF`;
  return btoa(out);
}
function ico(png,w,h){
  const n=png.length,le=(v,k)=>String.fromCharCode(...[...Array(k)].map((_,i)=>(v>>>(8*i))&255));
  return btoa(le(0,2)+le(1,2)+le(1,2)+le(w%256,1)+le(h%256,1)+le(0,2)+le(1,2)+le(32,2)+le(n,4)+le(22,4)+png);
}
async function convertPicture(file){
  try{
    const img=await createImageBitmap(file);
    const paint=(scale,type,q)=>{const c=el('canvas'),ic=pictureAs==='ico',fit=ic?Math.min(1,256/Math.max(img.width,img.height)):scale;c.width=Math.max(1,Math.round(img.width*fit));c.height=Math.max(1,Math.round(img.height*fit));const g=c.getContext('2d');if(type==='image/jpeg'){g.fillStyle='#fff';g.fillRect(0,0,c.width,c.height)}g.drawImage(img,0,0,c.width,c.height);return[c.toDataURL(type,q),c.width,c.height]};
    const type={png:'image/png',jpg:'image/jpeg',webp:'image/webp',pdf:'image/jpeg',ico:'image/png'}[pictureAs];
    let scale=1,q=.92,[url,w,h]=paint(scale,type,q);
    // Lower the quality, then the size, until it fits.
    for(let i=0;pictureMax&&pictureAs!=='ico'&&bytesOf(url).length>pictureMax*1024&&i<25;i++){if(q>.5&&type!=='image/png')q-=.1;else scale*=.82;[url,w,h]=paint(scale,type,q)}
    const data=pictureAs==='pdf'?pdf(bytesOf(url),w,h):pictureAs==='ico'?ico(bytesOf(url),w,h):url.slice(url.indexOf(',')+1);
    const r=await call('save',{name:file.name.replace(/\.[^.]*$/,''),ext:pictureAs,data});
    pictureNote=`Saved ${r.file} in Downloads (${Math.round(atob(data).length/1024)} KB).`;
  }catch(e){pictureNote=e.message||'That file could not be read as a picture.'}
  pinned=false;draw();
}
addPage('Tools','Convert',{still:true,draw(){
  const pick=el('input',{class:'field',type:'file',accept:'image/*','aria-label':'Picture',onclick:()=>pinned=true,oncancel:()=>pinned=false,onchange:e=>e.target.files[0]&&convertPicture(e.target.files[0])});
  return grid('1fr',null,tile('Picture converter','sky col',el('div',{class:'row'},['png','jpg','webp','pdf','ico'].map(t=>pill(t.toUpperCase(),pictureAs===t,()=>{pictureAs=t;draw()}))),el('div',{class:'row'},el('span',{},'Keep under'),[0,100,200,500,1024].map(k=>pill(k?(k>=1024?'1 MB':k+' KB'):'Any size',pictureMax===k,()=>{pictureMax=k;draw()}))),pick,el('div',{},pictureNote||'Choose a picture. The new one is saved in Downloads. Nothing is uploaded.')));
}});

// ---- a message across the screen
let banner=Object.assign({text:'Back in 10 minutes',color:'#ffc9a3',motion:'pulse',on:false},load('banner',{}),{on:false});
const showBanner=on=>{banner.on=on;save('banner',banner);send('banner',{text:on?banner.text:'',color:banner.color,motion:banner.motion});draw()};
addPage('Tools','Banner',{draw(){
  return grid('1fr',null,tile('Message across your screen','rose col',field('Your message',{value:banner.text,maxlength:120,oninput:e=>banner.text=e.target.value}),
    el('div',{class:'row'},['#ffc9a3','#cdbcff','#b9ead9','#ffc2d1','#bfe0ff','#ffe066'].map(c=>{const b=x('Colour '+c,banner.color===c?'\uE73E':'',()=>{banner.color=c;banner.on?showBanner(true):draw()});b.style.background=c;b.style.color='#231f2b';return b})),
    el('div',{class:'row'},[['','Still'],['pulse','Pulse'],['slide','Slide']].map(([v,n])=>pill(n,banner.motion===v,()=>{banner.motion=v;banner.on?showBanner(true):draw()}))),
    el('div',{class:'row'},pill(banner.on?'Update':'Show banner',true,()=>showBanner(true)),banner.on&&pill('Hide',false,()=>showBanner(false))),hint('Clicks pass through it.')));
}});

// ---- website visitors and money (the user's own accounts)
let visits=null,money=null,visitsNote='',moneyNote='';
async function fetchVisits(){visitsNote='Loading...';draw();try{visits=await call('analytics');visitsNote=''}catch(e){visitsNote=e.message}redraw()}
async function fetchMoney(){moneyNote='Loading...';draw();const day=new Date();day.setHours(0,0,0,0);try{money=await call('revenue',{since:Math.floor(day/1000)});moneyNote=''}catch(e){moneyNote=e.message}redraw()}
const cents=(n,c)=>{try{const f=new Intl.NumberFormat('en-IN',{style:'currency',currency:c});return f.format(n/10**f.resolvedOptions().maximumFractionDigits)}catch{return(n/100)+' '+c}};
addPage('Tools','Business',{draw(){
  const s=money?.stripe,g=money?.gumroad;
  const top=(title,rows,key)=>[el('b',{},title),...(rows||[]).map(r=>el('div',{class:'between soft'},el('span',{class:'cut'},r[key]),el('span',{},r.visitors)))];
  return grid('1fr 1fr',null,
    tile('Website','sky col',el('div',{},pill('Refresh',true,fetchVisits)),hint(visitsNote||(!visits?'Connects to Plausible with your key.':'')),visits&&[el('span',{class:'huge'},visits.now),el('div',{},`on ${visits.site} now · ${visits.visitors} visitors, ${visits.views} views today`),top('Pages',visits.pages,'page'),top('Sources',visits.sources,'source'),top('Countries',visits.countries,'country')]),
    tile('Revenue today','mint col',el('div',{},pill('Refresh',true,fetchMoney)),hint(moneyNote||(!money?'Connects to Stripe or Gumroad with your key. A read-only key is enough.':'')),
      s&&[...Object.entries(s.today).map(([c,t])=>el('div',{},el('span',{class:'huge'},cents(t.gross,c)),el('div',{},`${t.sales} sales · fees ${cents(t.fee,c)} · net ${cents(t.net,c)}`))),!Object.keys(s.today).length&&el('div',{class:'mid'},'No Stripe sales yet'),...(s.available||[]).map(a=>el('div',{class:'soft'},'Stripe balance: '+cents(a.amount,a.currency.toUpperCase()))),s.more&&hint('Only the latest 100 entries are counted.')],
      g&&el('div',{},el('span',{class:'mid'},cents(g.cents,'USD')),el('div',{},`${g.sales} Gumroad sales since midnight`))));
}});

// ---- settings
const keys=[['ai','Claude or Gemini API key','For Ask and Translate'],['calendar','Calendar link (iCal)','Google Calendar: Settings → Secret address in iCal format'],['plausible','Plausible API key','Website visitors'],['plausible_site','Plausible site name','e.g. example.com'],['stripe','Stripe restricted key','Read access to balance'],['gumroad','Gumroad access token','Sales']];
const choice=(label,key,options)=>el('div',{class:'col'},el('b',{},label),el('div',{class:'row'},options.map(([v,n])=>pill(n,prefs[key]===v,()=>setPref(key,v)))));
addPage('Tools','Settings',{watch:['lamp','startup','keys'],draw(){
  return grid('1fr 1fr',null,
    tile('Island','col',el('div',{},pill('Change the look',true,()=>go('Look'))),choice('Opens on','openOn',[['hover','Hover'],['click','Click'],['shortcut','Ctrl+Alt+Space only']]),choice('Lyrics','lyrics',[[true,'On'],[false,'Off']]),choice('In fullscreen games','stay',[[false,'Hide'],[true,'Stay, show PC load']]),
      el('b',{},'Night lamp'),el('div',{class:'row'},['Off','Low','Medium','High'].map((n,i)=>pill(n,pc.lamp===i,()=>send('lamp',{level:i})))),
      el('b',{},'Start with Windows'),el('div',{},pill(pc.startup?'On':'Off',pc.startup,()=>send('startup',{on:!pc.startup}))),el('div',{},pill('Quit Nivi',false,()=>send('quit')))),
    tile('Your accounts and keys','col',keys.map(([name,label,why])=>{const has=pc.keys.includes(name);return el('div',{class:'col'},el('b',{},label+(has?' · saved':'')),el('div',{class:'line'},enter(has?'Paste a new one to replace':why+', then Enter',async v=>{await call('secret',{name,value:v});if(name==='calendar')calendarAt=0;tell('Saved',false);draw()},{type:'password'}),has&&x('Forget','\uE74D',async()=>{await call('secret',{name,value:''});if(name==='calendar')calendarAt=0;draw()})))}),
      el('b',{},'AI model (optional)'),field('Leave empty for the default',{value:prefs.model,oninput:e=>{prefs.model=e.target.value.trim();save('prefs',prefs)}}),hint('Keys are locked to your Windows account and stay on this PC.')));
}});

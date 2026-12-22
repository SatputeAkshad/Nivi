// Timers, water, calendar, world clocks, screen time and every reminder.

// ---- focus, countdown, stopwatch
let timer={mode:'Focus',total:1500,left:1500,ends:0,rounds:0},watch={since:0,held:0,laps:[]};
const timeLeft=()=>timer.ends?(timer.ends-Date.now())/1000:timer.left;
const watched=()=>(watch.held+(watch.since?Date.now()-watch.since:0))/1000;
function startTimer(){
  if(timer.ends){timer.left=timeLeft();timer.ends=0}else{if(timer.left<=0)timer.left=timer.total;timer.ends=Date.now()+timer.left*1000}
  draw();
}
function setTimer(mode,min){timer={mode,total:min*60,left:min*60,ends:0,rounds:timer.rounds};draw()}
everyBeat.push(()=>{
  if(!timer.ends||timeLeft()>0)return;
  timer.ends=0;
  if(timer.mode==='Focus'){timer.rounds++;const long=timer.rounds%4===0;tell(long?'Focus done. Take a long break.':'Focus done. Take a break.');setTimer('Break',long?15:5)}
  else if(timer.mode==='Break'){tell('Break over.');setTimer('Focus',25)}
  else{tell('Time is up.');timer.left=timer.total}
  redraw();
});

// ---- water
let water=load('drunk',{day:dayKey(),ml:0}),waterSet=Object.assign({goal:2000,every:0},load('waterset',{})),sipped=Date.now();
const drink=ml=>{if(water.day!==dayKey())water={day:dayKey(),ml:0};water.ml=Math.max(0,water.ml+ml);sipped=Date.now();save('drunk',water);draw()};

addPage('Time','Timers',{tick(){const l=$('#left');if(l)l.textContent=mmss(timeLeft());const w=$('#watch');if(w)w.textContent=mmss(watched())},draw(){
  if(water.day!==dayKey())water={day:dayKey(),ml:0};
  return grid('1fr 1fr 1fr',null,
    tile(timer.mode+(timer.rounds?' · '+timer.rounds+' done':''),'mint col',el('span',{class:'huge',id:'left'},mmss(timeLeft())),el('div',{class:'row'},[['Focus',25],['Break',5],['Long focus',50]].map(([n,m])=>pill(n,timer.mode===n,()=>setTimer(n,m)))),enter('Countdown: minutes',v=>{const m=Math.min(1440,parseFloat(v));if(m>0){setTimer('Countdown',m);startTimer()}},{type:'number',min:1}),el('div',{class:'row'},pill(timer.ends?'Pause':'Start',true,startTimer),pill('Reset',false,()=>setTimer(timer.mode,timer.total/60)))),
    tile('Stopwatch','peach col',el('span',{class:'huge',id:'watch'},mmss(watched())),el('div',{class:'row'},pill(watch.since?'Stop':'Start',true,()=>{if(watch.since){watch.held+=Date.now()-watch.since;watch.since=0}else watch.since=Date.now();draw()}),pill('Lap',false,()=>{watch.laps.unshift(watched());draw()}),pill('Reset',false,()=>{watch={since:0,held:0,laps:[]};draw()})),watch.laps.map((s,i)=>el('div',{class:'between soft'},el('span',{},'Lap '+(watch.laps.length-i)),el('span',{},mmss(s))))),
    tile('Water today','sky col',el('span',{class:'huge'},water.ml+' ml'),meter('Goal '+waterSet.goal+' ml',100*water.ml/waterSet.goal),el('div',{class:'row'},pill('+250',true,()=>drink(250)),pill('+500',false,()=>drink(500)),pill('Undo 250',false,()=>drink(-250))),el('div',{class:'soft'},'Remind me to drink'),el('div',{class:'row'},[0,30,60,90].map(m=>pill(m?m+'m':'Off',waterSet.every===m,()=>{waterSet.every=m;sipped=Date.now();save('waterset',waterSet);draw()})))));
}});

// ---- calendar, with calendars subscribed by link
let events=load('events',[]),subscribed=load('subscribed',[]),calendarNote='',calendarAt=0,month=new Date(),picked=dayKey(),links2=load('publiccals',[]);
const HOLIDAYS='https://calendar.google.com/calendar/ical/en.indian%23holiday%40group.v.calendar.google.com/public/basic.ics';
function readCalendar(text){
  const lines=text.replace(/\r?\n[ \t]/g,'').split(/\r?\n/),out=[];let e=null;
  for(const l of lines){
    if(l==='BEGIN:VEVENT')e={};
    else if(l==='END:VEVENT'){if(e?.start&&e.name)out.push(e);e=null}
    else if(e){
      const i=l.indexOf(':'),key=l.slice(0,i).split(';')[0],v=l.slice(i+1);
      if(key==='SUMMARY')e.name=v.replace(/\\n/g,' ').replace(/\\(.)/g,'$1');
      else if(key==='RRULE')e.every=/FREQ=(DAILY|WEEKLY|MONTHLY|YEARLY)/.exec(v)?.[1];
      else if(key==='DTSTART'){const m=v.match(/^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)\d\d(Z)?)?/);if(!m)continue;const[,y,mo,d,h,mi,z]=m;const at=z?new Date(Date.UTC(y,mo-1,d,h,mi)):new Date(y,mo-1,d,h||0,mi||0);e.start=at.getTime();e.timed=h!=null}
    }
  }
  return out;
}
// Repeating events are moved on to their next turn.
function nextTurn(e){
  const at=new Date(e.start),floor=new Date();floor.setHours(0,0,0,0);
  for(let i=0;e.every&&at<floor&&i<4000;i++){if(e.every==='DAILY')at.setDate(at.getDate()+1);else if(e.every==='WEEKLY')at.setDate(at.getDate()+7);else if(e.every==='MONTHLY')at.setMonth(at.getMonth()+1);else at.setFullYear(at.getFullYear()+1)}
  return{date:dayKey(at),time:e.timed?pad(at.getHours())+':'+pad(at.getMinutes()):'',name:e.name};
}
async function syncCalendars(){
  calendarAt=Date.now();
  const urls=[...links2,...(pc.keys.includes('calendar')?[null]:[])];
  if(!urls.length){subscribed=[];save('subscribed',subscribed);return}
  calendarNote='Updating...';
  try{
    const all=[];
    for(const url of urls){const r=await call('calendar',url?{url}:{});all.push(...readCalendar(r.ics))}
    const floor=dayKey();subscribed=all.map(nextTurn).filter(e=>e.date>=floor).sort((a,b)=>a.date.localeCompare(b.date)).slice(0,300);save('subscribed',subscribed);calendarNote='';
  }catch(e){calendarNote=e.message}
  redraw();
}
everyBeat.push(()=>{if(window.ipc&&pc.today&&Date.now()-calendarAt>3600000)syncCalendars()});
function upcoming(){
  const now=new Date();now.setHours(0,0,0,0);
  return[...events.map((e,i)=>({...e,i})),...subscribed].map(e=>({...e,days:Math.round((new Date(e.date+'T00:00')-now)/864e5)})).filter(e=>e.days>=0).sort((a,b)=>(a.date+(a.time||'')).localeCompare(b.date+(b.time||'')));
}
addPage('Time','Calendar',{draw(){
  const y=month.getFullYear(),m=month.getMonth(),first=new Date(y,m,1).getDay(),days=new Date(y,m+1,0).getDate();
  const all=upcoming(),has=new Set(all.map(e=>e.date));
  const cal=el('div',{class:'cal'},['S','M','T','W','T','F','S'].map(d=>el('b',{},d)));
  for(let i=0;i<first;i++)cal.append(el('span'));
  for(let i=1;i<=days;i++){const k=dayKey(new Date(y,m,i));cal.append(el('button',{class:[k===dayKey()?'today':'',k===picked?'picked':'',has.has(k)?'has':''].join(' '),onclick:()=>{picked=k;draw()}},String(i)))}
  const at=field('Time',{type:'time'});at.style.width='110px';
  return grid('1fr 1.1fr',null,
    tile(null,'col',el('div',{class:'between'},x('Previous month','\uE76B',()=>{month=new Date(y,m-1,1);draw()}),el('b',{},month.toLocaleString('en',{month:'long',year:'numeric'})),x('Next month','\uE76C',()=>{month=new Date(y,m+1,1);draw()})),cal,
      el('div',{class:'line'},enter('Event on '+new Date(picked+'T12:00').toLocaleDateString('en',{day:'numeric',month:'short'})+', then Enter',text=>{const u=understand(text,picked);events.push({date:u.date,time:at.value||u.time,name:u.name});save('events',events);picked=u.date;tell('Added for '+u.date+(at.value||u.time?' at '+(at.value||u.time):''),false);draw()}),at)),
    tile('Coming up','peach col',el('div',{class:'list'},all.length?all.slice(0,30).map(e=>item('\uE787',e.name,(e.days===0?'today':e.days===1?'tomorrow':e.days+' days')+(e.time?' · '+e.time:''),e.i!=null?()=>{events.splice(e.i,1);save('events',events);draw()}:null)):hint('No events. Your own are removed by tapping them.')),
      el('div',{class:'row'},pill(links2.includes(HOLIDAYS)?'India holidays on':'Add India holidays',links2.includes(HOLIDAYS),()=>{links2=links2.includes(HOLIDAYS)?[]:[HOLIDAYS];save('publiccals',links2);syncCalendars();draw()}),pill('Refresh',false,syncCalendars)),
      hint(calendarNote||(pc.keys.includes('calendar')?'Your calendar link is connected.':'Connect Google Calendar in Tools → Settings.'))));
}});

// ---- world clocks
let zones=load('zones',['Europe/London','America/New_York','Asia/Tokyo']);
const place=z=>z.split('/').pop().replace(/_/g,' ');
addPage('Time','World',{draw(){
  const all=Intl.supportedValuesOf('timeZone');
  const colors=['peach','lilac','mint','rose','sky'];
  return grid('repeat(3,1fr)','34px repeat(2,minmax(0,1fr))',
    span(el('div',{class:'line'},enter('Add a city: type, e.g. Paris, then Enter',v=>{const z=all.find(z=>place(z).toLowerCase()===v.toLowerCase())||all.find(z=>z.toLowerCase().includes(v.toLowerCase().replace(/ /g,'_')));if(z&&!zones.includes(z)){zones.push(z);save('zones',zones);draw()}else tell('No city by that name',false)},{list:'zones'}),el('datalist',{id:'zones'},all.map(z=>el('option',{value:place(z)})))),3),
    tile('Here','night',el('span',{class:'huge'},time()),el('div',{},new Date().toLocaleDateString('en',{weekday:'long'}))),
    zones.slice(0,5).map((z,i)=>tile(el('span',{class:'between grow'},place(z),x('Remove','\uE711',()=>{zones.splice(i,1);save('zones',zones);draw()})),colors[i%5],el('span',{class:'huge'},time(new Date(),z)),el('div',{},new Date().toLocaleDateString('en',{weekday:'long',timeZone:z})))));
}});

// ---- screen time
let limit=load('limit',0);
const screenDay=d=>Object.entries(pc.screen[d]||{}).sort((a,b)=>b[1]-a[1]);
const screenToday=()=>screenDay(pc.today).reduce((n,[,s])=>n+s,0);
addPage('Time','Screen',{watch:['screen'],draw(){
  const apps=screenDay(pc.today),top=apps[0]?.[1]||1;
  const week=[...Array(7)].map((_,i)=>{const d=new Date(Date.now()-(6-i)*864e5),total=screenDay(dayKey(d)).reduce((n,[,s])=>n+s,0);return[d.toLocaleDateString('en',{weekday:'narrow'}),total,hm(total)]});
  return grid('1.3fr 1fr',null,
    tile('Today · '+hm(screenToday()),'col',apps.length?apps.slice(0,8).map(([n,s])=>meter(n,100*s/top,hm(s))):hint('Counting while Nivi runs.')),
    tile('Last 7 days','sky col',bars(week),el('div',{},'Daily limit'),el('div',{class:'row'},[0,2,4,6,8].map(h=>pill(h?h+'h':'Off',limit===h,()=>{limit=h;save('limit',h);draw()}))),hint('Kept on this PC only.')));
}});

// ---- reminders
let reminded=load('reminded',{});
function once(key,text){
  if(reminded[key])return;
  reminded[key]=Date.now();
  for(const[k,at]of Object.entries(reminded))if(Date.now()-at>3*864e5)delete reminded[k];
  save('reminded',reminded);tell(text);
}
let checked=0;
everyBeat.push(()=>{
  if(Date.now()-checked<5000)return;checked=Date.now();
  const now=Date.now(),due=at=>now>=at&&now-at<10*60000;
  for(const t of todos)if(!t.done&&t.due&&now>=new Date(t.due).getTime())once('todo '+t.text+t.due,'To do: '+t.text);
  for(const e of upcoming())if(e.days===0&&e.time&&due(new Date(e.date+'T'+e.time).getTime()-10*60000))once('event '+e.name+e.date,e.name+' at '+e.time);
  if(prayer.notify&&city)for(const[n,at]of prayerTimes(new Date(),city.lat,city.lon))if(n!=='Sunrise'&&due(at.getTime()))once('prayer '+n+dayKey(),'Time to pray: '+n);
  if(waterSet.every&&now-sipped>waterSet.every*60000){sipped=now;tell('Time for some water.')}
  if(limit&&screenToday()>limit*3600)once('limit '+dayKey(),`That's ${limit} hours of screen today.`);
});

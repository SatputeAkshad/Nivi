// Home, weather, prayer times, music with lyrics, sounds and breathing.

// ---- weather (only the city is sent, to open-meteo.com)
let city=load('city',null),weather=null,weatherAt=0,weatherNote='';
const codes={0:'Clear',1:'Mostly clear',2:'Partly cloudy',3:'Cloudy',45:'Fog',48:'Fog',51:'Drizzle',53:'Drizzle',55:'Drizzle',61:'Light rain',63:'Rain',65:'Heavy rain',71:'Snow',73:'Snow',75:'Snow',80:'Showers',81:'Showers',82:'Heavy showers',95:'Thunderstorm'};
const degrees=c=>Math.round(prefs.fahrenheit?c*1.8+32:c)+'°';
async function getWeather(){
  if(!city||Date.now()-weatherAt<900000)return;weatherAt=Date.now();
  try{
    const r=await fetch(`https://api.open-meteo.com/v1/forecast?latitude=${+city.lat}&longitude=${+city.lon}&current=temperature_2m,weather_code,relative_humidity_2m,wind_speed_10m,uv_index&hourly=temperature_2m&forecast_hours=12&daily=temperature_2m_max,temperature_2m_min,weather_code,uv_index_max&timezone=auto&forecast_days=5`);
    if(!r.ok)throw 0;weather=await r.json();weatherNote='';
  }catch{weatherNote='Weather could not be reached.';weatherAt=Date.now()-840000}
  redraw();
}
everyBeat.push(getWeather);
async function setCity(name){
  weatherNote='Looking...';draw();
  try{
    const r=await(await fetch('https://geocoding-api.open-meteo.com/v1/search?count=1&name='+encodeURIComponent(name))).json();
    const c=r.results?.[0];
    if(!c)weatherNote='No city by that name.';else{city={name:c.name,lat:c.latitude,lon:c.longitude};save('city',city);weather=null;weatherAt=0;weatherNote='';getWeather()}
  }catch{weatherNote='Weather could not be reached.'}
  draw();
}
addPage('Home','Weather',{draw(){
  const w=weather?.current,d=weather?.daily,h=weather?.hourly;
  return grid('1fr 1.35fr',null,
    tile(city?city.name:'Your city','lilac col',w&&el('span',{class:'huge'},degrees(w.temperature_2m)),w&&el('div',{},`${codes[w.weather_code]??''} · humidity ${w.relative_humidity_2m}% · wind ${Math.round(w.wind_speed_10m)} km/h · UV ${Math.round(w.uv_index)}`),enter('Type a city and press Enter',setCity),el('div',{class:'row'},pill('°C',!prefs.fahrenheit,()=>setPref('fahrenheit',false)),pill('°F',prefs.fahrenheit,()=>setPref('fahrenheit',true))),hint(weatherNote||'Only the city is sent, to open-meteo.com.')),
    tile('Next hours and days','col',h?bars(h.time.map((t,i)=>[new Date(t).getHours(),h.temperature_2m[i]-Math.min(...h.temperature_2m)+2,degrees(h.temperature_2m[i])])):hint('Appears once a city is chosen.'),
      ...(d?d.time.map((t,i)=>el('div',{class:'between'},el('b',{},new Date(t+'T12:00').toLocaleDateString('en',{weekday:'short'})),el('span',{class:'soft grow'},codes[d.weather_code[i]]??''),el('span',{},`${degrees(d.temperature_2m_max[i])} / ${degrees(d.temperature_2m_min[i])}`))):[])));
}});

// ---- prayer times, worked out here from the sun's position
const methods={'Muslim World League':[18,17],'Karachi':[18,18],'ISNA':[15,15],'Egypt':[19.5,17.5],'Umm al-Qura':[18.5,0]};
let prayer=Object.assign({method:'Karachi',asr:1,notify:false},load('prayer',{}));
function prayerTimes(date,lat,lon){
  const rad=Math.PI/180,sin=a=>Math.sin(a*rad),cos=a=>Math.cos(a*rad),fix=(a,n)=>((a%n)+n)%n;
  const zone=-date.getTimezoneOffset()/60;
  const d=Date.UTC(date.getFullYear(),date.getMonth(),date.getDate(),12)/864e5-10957.5-lon/360;
  const g=357.529+0.98560028*d,q=280.459+0.98564736*d,L=q+1.915*sin(g)+0.02*sin(2*g),e=23.439-0.00000036*d;
  const ra=Math.atan2(cos(e)*sin(L),cos(L))/rad/15,decl=Math.asin(sin(e)*sin(L))/rad;
  let eq=fix(q/15,24)-fix(ra,24);eq=fix(eq+12,24)-12;
  const noon=12+zone-lon/15-eq;
  const away=angle=>{const c=(-sin(angle)-sin(lat)*sin(decl))/(cos(lat)*cos(decl));return Math.abs(c)>1?NaN:Math.acos(c)/rad/15};
  const[fajr,isha]=methods[prayer.method];
  const asr=away(-Math.atan(1/(prayer.asr+Math.tan(Math.abs(lat-decl)*rad)))/rad);
  const sunset=noon+away(0.833);
  return [['Fajr',noon-away(fajr)],['Sunrise',noon-away(0.833)],['Dhuhr',noon],['Asr',noon+asr],['Maghrib',sunset],['Isha',isha?noon+away(isha):sunset+1.5]]
    .filter(p=>!isNaN(p[1])).map(([n,h])=>{const at=new Date(date);at.setHours(0,Math.round(h*60),0,0);return[n,at]});
}
const nextPrayer=()=>city?[...prayerTimes(new Date(),city.lat,city.lon),...prayerTimes(new Date(Date.now()+864e5),city.lat,city.lon)].find(([n,at])=>n!=='Sunrise'&&at>Date.now()):null;
const keepPrayer=()=>{save('prayer',prayer);draw()};
addPage('Home','Prayer',{draw(){
  const next=nextPrayer();
  return grid('1fr 1fr',null,
    tile(city?'Today in '+city.name:'Prayer times','mint col',...(city?prayerTimes(new Date(),city.lat,city.lon).map(([n,at])=>el('div',{class:'between'+(next&&next[0]===n?' mid':'')},el('span',{},n),el('span',{},time(at)))):[hint('Choose a city on the Weather page first.')])),
    tile('How they are worked out','col',select('Method',Object.keys(methods),prayer.method,v=>{prayer.method=v;keepPrayer()}),el('div',{class:'row'},pill('Asr: standard',prayer.asr===1,()=>{prayer.asr=1;keepPrayer()}),pill('Asr: Hanafi',prayer.asr===2,()=>{prayer.asr=2;keepPrayer()})),pill(prayer.notify?'Reminders on':'Remind me at each time',prayer.notify,()=>{prayer.notify=!prayer.notify;keepPrayer()}),hint('Worked out on this PC. Check them against your local mosque.')));
}});

// ---- moon
function moonNow(){
  const p=(((Date.now()/1000-947182440)/(29.530588853*86400))%1+1)%1;
  return{name:['New moon','Waxing crescent','First quarter','Waxing gibbous','Full moon','Waning gibbous','Last quarter','Waning crescent'][Math.round(p*8)%8],lit:Math.round((1-Math.cos(2*Math.PI*p))*50)};
}

// ---- music and lyrics (the song's name goes to lrclib.net)
let lyrics={key:'',lines:[],note:''},musicAt=Date.now();
function musicChanged(){
  const m=pc.music,key=m?m.title+'\n'+m.artist:'';
  if(key===lyrics.key)return;
  lyrics={key,lines:[],note:m&&prefs.lyrics?'Looking for lyrics...':''};
  if(!m||!prefs.lyrics)return;
  fetch('https://lrclib.net/api/search?track_name='+encodeURIComponent(m.title)+'&artist_name='+encodeURIComponent(m.artist)).then(r=>r.json()).then(all=>{
    if(lyrics.key!==key)return;
    const synced=all.filter(s=>s.syncedLyrics),best=synced.find(s=>Math.abs(s.duration-m.length)<4)||synced[0];
    if(best)lyrics.lines=best.syncedLyrics.split('\n').map(l=>{const k=l.match(/^\[(\d+):(\d+(?:\.\d+)?)\]\s?(.*)/);return k&&[+k[1]*60+ +k[2],k[3]||'♪']}).filter(Boolean);
    lyrics.note=best?'':all[0]?.plainLyrics?'':'No lyrics found for this song.';
    if(!best&&all[0]?.plainLyrics)lyrics.lines=all[0].plainLyrics.split('\n').map(t=>[-1,t]);
    if(isOpen())redraw();
  }).catch(()=>{if(lyrics.key===key)lyrics.note='Lyrics could not be reached.'});
}
let stamp={position:0,at:0};
function position(){
  const m=pc.music;if(!m)return 0;
  if(m.position!==stamp.position)stamp={position:m.position,at:Date.now()};
  return m.position+(m.playing?Math.min(2,(Date.now()-stamp.at)/1000):0);
}
function lyricIndex(){const at=position()+0.3;let i=-1;while(i+1<lyrics.lines.length&&lyrics.lines[i+1][0]>=0&&lyrics.lines[i+1][0]<=at)i++;return i}
const currentLyric=()=>{const i=lyricIndex();return i>=0?lyrics.lines[i][1]:''};

function player(){
  const m=pc.music;
  const key=(glyph,name,action,cls)=>el('button',{class:'round ic '+(cls||''),'aria-label':name,onclick:()=>send('music',{action})},glyph);
  const bar=el('div',{class:'bar',id:'progress',onclick:e=>{if(m?.length){const r=e.currentTarget.getBoundingClientRect();send('music',{action:'seek',to:Math.round(m.length*(e.clientX-r.left)/r.width)})}}},el('i'));
  return tile('Now playing','night spread',
    el('div',{class:'line'},m?.art?el('img',{class:'art',src:m.art,alt:'',onload:e=>tint(e.target)}):el('div',{class:'art'}),el('div',{class:'grow'},el('div',{class:'mid cut'},m?m.title:'Nothing playing'),el('div',{class:'soft cut'},m?m.artist:'Start a song anywhere')),m?el('span',{class:'wave'+(m.playing?' on':''),'aria-hidden':'true'},...[1,2,3,4,5].map(()=>el('i'))):null),
    bar,el('div',{class:'between soft'},el('span',{id:'at'},'0:00'),el('span',{},m?.length?mmss(m.length):'')),
    el('div',{class:'row'},key('\uE892','Previous','previous'),key(m?.playing?'\uE769':'\uE768','Play or pause','toggle','main'),key('\uE893','Next','next')));
}
// The edge light takes its colour from the cover.
function tint(img){
  if(prefs.edgeColor)return;
  const c=el('canvas');c.width=c.height=8;const g=c.getContext('2d');g.drawImage(img,0,0,8,8);
  const d=g.getImageData(0,0,8,8).data;let best=[255,157,108],score=-1;
  for(let i=0;i<d.length;i+=4){const s=Math.max(d[i],d[i+1],d[i+2])-Math.min(d[i],d[i+1],d[i+2]);if(s>score){score=s;best=[d[i],d[i+1],d[i+2]]}}
  document.documentElement.style.setProperty('--glow',`rgb(${best})`);
}
function followMusic(){
  const bar=$('#progress i');
  if(bar&&pc.music?.length)bar.style.width=Math.min(100,100*position()/pc.music.length)+'%';
  const at=$('#at');if(at)at.textContent=mmss(position());
  const box=$('#lyrics');
  if(box){const i=lyricIndex();if(box.dataset.i!=i){box.dataset.i=i;[...box.children].forEach((p,n)=>p.classList.toggle('on',n===i));if(box.children[i])box.parentElement.scrollTop=box.children[i].offsetTop-box.parentElement.offsetTop-90}}
}
addPage('Music','Player',{watch:['music','volume'],tick:followMusic,draw(){
  return grid('1fr 1.1fr',null,player(),
    tile('Lyrics','',lyrics.lines.length?el('div',{class:'lyrics',id:'lyrics'},...lyrics.lines.map(l=>el('p',{},l[1]))):hint(!prefs.lyrics?'Lyrics are off. Turn them on in Tools → Settings.':lyrics.note||'Play a song to see its lyrics. Its name is sent to lrclib.net.')));
}});
addPage('Music','Sounds',{watch:['sound','volume'],draw(){
  return grid('repeat(3,1fr)','minmax(0,1fr) 28px 28px',...[['Rain','\uEB42','sky'],['Lofi keys','\uE8D6','rose'],['Night waves','\uE708','lilac']].map(([n,i,c])=>el('button',{class:'sound '+(pc.sound===n?'on':c),onclick:()=>send('sound',{name:n})},el('i',{class:'ic'},i),el('b',{},n),el('span',{class:'soft'},pc.sound===n?'Playing. Tap to stop':'Tap to play'))),
    span(el('div',{class:'row'},el('b',{},'Sleep timer'),...[0,15,30,60].map(m=>pill(m?m+' min':'Off',sleep.minutes===m,()=>{sleep={minutes:m,ends:m?Date.now()+m*60000:0};draw()}))),3),
    span(el('div',{class:'line'},el('b',{},'Volume'),el('input',{type:'range',min:0,max:100,value:pc.volume??50,'aria-label':'Volume',oninput:e=>send('volume',{level:+e.target.value})})),3));
}});
let sleep={minutes:0,ends:0};
everyBeat.push(()=>{if(sleep.ends&&Date.now()>=sleep.ends){sleep={minutes:0,ends:0};send('sleep');redraw()}});
addPage('Music','Breathe',{still:true,draw(){return grid('1fr',null,tile(null,'rose col',el('div',{class:'orb'}),el('div',{},'Breathe in for 4, hold for 7, out for 8.')))}});

// ---- home: music, the clock and four places for what you like
const widgets={
  weather:['Weather','lilac',()=>[el('span',{class:'huge'},weather?degrees(weather.current.temperature_2m):'--'),el('div',{},weather?codes[weather.current.weather_code]??'':city?'Loading':'Choose a city')],['Home','Weather']],
  focus:['Focus','mint',()=>[el('span',{class:'huge',id:'left'},mmss(timeLeft())),pill(timer.ends?'Pause':'Start',!!timer.ends,e=>{e.stopPropagation();startTimer()})],['Time','Timers']],
  clip:['Last copied','',()=>[el('div',{class:'list'},pc.clips.length?pc.clips.slice(0,2).map(c=>item('\uE8C8',c.text,null,e=>{e.stopPropagation();send('clip_copy',{clip:c.id})})):hint('Copy something and it shows here.'))],['Stash','Clipboard']],
  pc:['This PC','',()=>[meter('CPU',pc.cpu),meter('Memory',pc.memory),meter('Disk',pc.disk)],['Tools','System']],
  water:['Water','sky',()=>[el('span',{class:'huge'},water.ml+' ml'),pill('+ 250 ml',true,e=>{e.stopPropagation();drink(250)})],['Time','Timers']],
  moon:['Moon tonight','lilac',()=>{const m=moonNow();return[el('span',{class:'huge'},m.lit+'%'),el('div',{},m.name)]},null],
  todo:['To do','peach',()=>{const t=todos.filter(t=>!t.done);return[el('span',{class:'huge'},t.length),el('div',{class:'cut'},t[0]?.text||'All done')]},['Stash','To do']],
  next:['Coming up','peach',()=>{const e=upcoming()[0];return e?[el('span',{class:'mid'},e.days===0?'Today':e.days===1?'Tomorrow':'In '+e.days+' days'),el('div',{class:'cut'},e.name)]:[hint('Add an event in Time → Calendar.')]},['Time','Calendar']],
  world:['Elsewhere','',()=>zones.slice(0,3).map(z=>el('div',{class:'between'},el('span',{class:'cut'},place(z)),el('b',{},time(new Date(),z)))),['Time','World']],
  prayer:['Next prayer','mint',()=>{const p=nextPrayer();return p?[el('span',{class:'huge'},time(p[1]).replace(/ ?[ap]m/i,'')),el('div',{},p[0])]:[hint('Choose a city first.')]},['Home','Prayer']],
  screen:['Screen time','sky',()=>[el('span',{class:'huge'},hm(screenToday())),el('div',{},'today')],['Time','Screen']],
  agents:['Claude Code','rose',()=>{const s=pc.agents.sessions;return[el('span',{class:'mid'},s.length?s.length+' running':'Quiet'),el('div',{class:'cut'},s[0]?.doing||'')]},['AI','Code']],
};
let editing=false;
function slot(i){
  const key=prefs.slots[i],[title,cls,body,to]=widgets[key]||widgets.weather;
  if(editing)return tile('Place '+(i+1),'widget '+cls,select('Widget',Object.entries(widgets).map(([k,w])=>[k,w[0]]),key,v=>{const s=[...prefs.slots];s[i]=v;setPref('slots',s)}));
  return el('div',{class:'tile widget '+cls,onclick:()=>to&&go(...to)},el('h2',{},title),...body());
}
addPage('Home','Today',{watch:['music','clips','agents'],tick:()=>{followMusic();const l=$('#left');if(l)l.textContent=mmss(timeLeft())},draw(){
  return grid('1.4fr 1fr 1fr','54px minmax(0,1fr) minmax(0,1fr)',span(player(),0,3),
    span(el('section',{class:'tile peach between'},el('div',{},el('span',{class:'mid'},time()),el('div',{class:'soft'},new Date().toLocaleDateString('en-IN',{weekday:'long',day:'numeric',month:'long'}))),x(editing?'Done':'Choose widgets',editing?'\uE73E':'\uE70F',()=>{editing=!editing;draw()},editing)),2),
    slot(0),slot(1),slot(2),slot(3));
}});
// The order pages are listed in.
rooms.Home={Today:rooms.Home.Today,Weather:rooms.Home.Weather,Prayer:rooms.Home.Prayer};

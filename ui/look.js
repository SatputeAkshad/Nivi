// How the island looks and behaves: everything here shows at once and is remembered.

// Black or white, whichever reads better on a colour.
const readable=hex=>{const[r,g,b]=[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16));return r*.299+g*.587+b*.114>140?'#231f2b':'#f6f3fb'};
const DEFAULTS={theme:'ios',zoom:1,style:'island',corners:'round',font:'default',tiles:'colour',bg:'',accent:'',moon:'',edgeColor:'',edgeStyle:'breathe',glass:100,edge:false,pet:true,eyes:'sleepy',follow:true,
  closedW:230,closedH:37,openW:740,openH:400,radiusClosed:22,radiusOpen:42,gap:8,side:'center',closedGlass:100,clockSize:100,
  openOn:'hover',hoverDelay:0,closeDelay:450,popupTime:6,idle:'clock',date:'off',title:false,closedLyrics:true,message:'',greeting:'',wallDim:45,
  shrink:'apps',mark:'logo',language:'en',popNotices:true,checkUpdates:true,autoInstall:false,popVolume:true,popMute:true,popCaps:true,popPower:true,offRooms:[],offPages:[],order:[]};
function paint(){
  const root=document.documentElement,set=(k,v)=>v?root.style.setProperty(k,v):root.style.removeProperty(k);
  Object.assign(root.dataset,{corners:prefs.corners,font:prefs.font,tiles:prefs.tiles,edge:prefs.edgeStyle,eyes:prefs.eyes,idle:prefs.idle,mark:prefs.mark});
  const bg=prefs.bg,ink=bg&&readable(bg);
  set('--paper',bg);set('--ink',ink);
  set('--card',bg&&`color-mix(in srgb, ${bg} 82%, ${ink==='#231f2b'?'#fff':'#8d86a8'})`);
  set('--soft',bg&&`color-mix(in srgb, ${ink} 62%, ${bg})`);
  set('--wash',bg&&`color-mix(in srgb, ${ink} 9%, transparent)`);
  set('--night',prefs.accent);set('--on-night',prefs.accent&&readable(prefs.accent));
  set('--moon',prefs.moon);
  set('--glass',prefs.glass+'%');set('--closed-glass',prefs.closedGlass+'%');
  set('--glow',prefs.edgeColor);
  set('--closed-w',prefs.closedW+'px');set('--closed-h',prefs.closedH+'px');
  set('--open-w',prefs.openW+'px');set('--open-h',prefs.openH+'px');
  // The presets round less than the sliders say.
  set('--r-closed',(prefs.corners==='sharp'?4:prefs.radiusClosed)+'px');
  set('--r-open',(prefs.corners==='sharp'?4:prefs.corners==='soft'?18:prefs.radiusOpen)+'px');
  set('--clock',13*prefs.clockSize/100+'px');
  const wall=load('wall','');
  root.dataset.wall=wall?'on':'';
  set('--wall',wall&&`url(${wall})`);set('--wall-dim',prefs.wallDim+'%');
}

const swatches=(key,colours,first)=>el('div',{class:'row'},
  pill(first,!prefs[key],()=>setPref(key,'')),
  colours.map(c=>{const b=x('Colour '+c,prefs[key]===c?'\uE73E':'',()=>setPref(key,c));b.style.background=c;b.style.color=readable(c);b.classList.add('swatch');return b}),
  // Any other colour. The island stays open while Windows' picker is up.
  el('input',{type:'color',class:'picker',title:'Pick any colour','aria-label':'Pick any colour',value:prefs[key]||'#888888',onclick:()=>pinned=true,onchange:e=>{pinned=false;setPref(key,e.target.value)},onblur:()=>pinned=false}));
const option=(label,content)=>el('div',{class:'option'},el('b',{},label),content);
const pick=(key,options)=>el('div',{class:'row'},options.map(([v,n])=>pill(n,prefs[key]===v,()=>setPref(key,v))));
const onOff=key=>el('div',{class:'row'},pill(prefs[key]?'On':'Off',!!prefs[key],()=>setPref(key,!prefs[key]),{class:'pill switch'+(prefs[key]?' on':''),'aria-pressed':String(!!prefs[key])}));
// A slider that changes the look as it is dragged, without redrawing itself away.
const slide=(label,key,min,max,step,unit='')=>{const shown=el('small',{},prefs[key]+unit);return el('div',{class:'option wide'},el('b',{},label),el('input',{type:'range',min,max,step,value:prefs[key],'aria-label':label,oninput:e=>{prefs[key]=+e.target.value;shown.textContent=prefs[key]+unit;save('prefs',prefs);paint();sized=''}}),shown)};
const words=(label,key,placeholder)=>option(label,field(placeholder,{value:prefs[key],maxlength:60,oninput:e=>{prefs[key]=e.target.value;save('prefs',prefs)}}));

// A picture of your own behind the island, shrunk before it is kept.
function choosePicture(){
  pinned=true;
  const input=el('input',{type:'file',accept:'image/*',onchange:async()=>{
    pinned=false;
    const file=input.files[0];if(!file)return;
    try{
      const img=await createImageBitmap(file),scale=Math.min(1,1200/Math.max(img.width,img.height)),c=el('canvas');
      c.width=Math.round(img.width*scale);c.height=Math.round(img.height*scale);c.getContext('2d').drawImage(img,0,0,c.width,c.height);
      save('wall',c.toDataURL('image/jpeg',.85));paint();draw();
    }catch{tell('That picture could not be read.',false)}
  },oncancel:()=>pinned=false});
  input.click();
}
const KEPT=['cleared','prefs','wall','book','todos','links','events','publiccals','waterset','city','zones','limit','prayer'];
async function exportAll(){
  const data={};for(const k of KEPT)if(localStorage.getItem(k)!=null)data[k]=localStorage.getItem(k);
  const bytes=new TextEncoder().encode(JSON.stringify(data));let s='';for(const b of bytes)s+=String.fromCharCode(b);
  try{const r=await call('save',{name:'Nivi backup',ext:'json',data:btoa(s)});tell('Saved to Downloads: '+r.file,false)}catch(e){tell(e.message,false)}
}
function restoreAll(){
  pinned=true;
  const input=el('input',{type:'file',accept:'.json',onchange:async()=>{
    pinned=false;
    try{const data=JSON.parse(await input.files[0].text());const keys=KEPT.filter(k=>typeof data[k]==='string');if(!keys.length)throw 0;keys.forEach(k=>localStorage.setItem(k,data[k]));location.reload()}catch{tell('That is not a Nivi backup.',false)}
  },oncancel:()=>pinned=false});
  input.click();
}

addPage('Look','Colours',{draw(){
  return grid('1.15fr 1fr',null,
    tile('Theme and colours','col',
      pick('theme',[['ios','iOS'],['paper','Paper'],['ink','Ink'],['black','Pure black'],['ember','Ember'],['meadow','Meadow'],['ocean','Ocean'],['sakura','Sakura'],['silver','Silver'],['vivid','Vivid'],['glass','Glass']]),
      option('Background',swatches('bg',['#ffffff','#000000','#1a1b3a','#10241f','#fde8d7'],'Theme')),
      option('Buttons',swatches('accent',['#e8692c','#d6336c','#7048e8','#1c7ed6','#2b8a3e'],'Theme')),
      option('Tiles',pick('tiles',[['colour','Colourful'],['plain','Plain'],['outline','Outlined']])),
      option('Font',pick('font',[['default','Clean'],['serif','Serif'],['mono','Code'],['hand','Hand']])),
      option('Wallpaper',el('div',{class:'row'},pill('Choose picture',false,choosePicture),load('wall','')?pill('Remove',false,()=>{localStorage.removeItem('wall');paint();draw()}):null)),
      slide('Dim it','wallDim',0,85,5,'%')),
    tile('Badge and light','col',
      option('Badge',pick('mark',[['logo','Logo'],['face','Face']])),
      option('Face colour',swatches('moon',['#ffe066','#cdbcff','#b9ead9','#ffc2d1','#e9ecef'],'Peach')),
      option('Moods',onOff('pet')),
      option('Eyes',pick('eyes',[['sleepy','Sleepy'],['round','Round'],['big','Big'],['bar','Robot']])),
      option('Eyes follow',onOff('follow')),
      option('Edge light',onOff('edge')),
      option('Its style',pick('edgeStyle',[['breathe','Breathing'],['solid','Steady'],['spin','Running']])),
      option('Its colour',swatches('edgeColor',['#4dabf7','#f783ac','#69db7c'],'Cover'))));
}});
addPage('Look','Shape',{draw(){
  return grid('1fr 1fr',null,
    tile('Closed','col',
      option('Shape',pick('style',[['island','Island'],['notch','Notch'],['line','Line']])),
      option('Position',pick('side',[['left','Left'],['center','Middle'],['right','Right']])),
      slide('Width','closedW',180,360,2),slide('Height','closedH',30,52,1),
      slide('Corners','radiusClosed',0,26,1),slide('From top','gap',0,30,1),
      slide('Solid','closedGlass',40,100,5,'%'),slide('Clock','clockSize',100,150,5,'%')),
    tile('Open','col',
      slide('Width','openW',660,880,10),slide('Height','openH',360,520,10),
      slide('Corners','radiusOpen',0,40,1),
      option('Presets',pick('corners',[['round','Round'],['soft','Soft'],['sharp','Sharp']])),
      slide('Solid','glass',50,100,5,'%'),
      option('All sizes',pick('zoom',[[.9,'S'],[1,'M'],[1.15,'L'],[1.3,'XL']])),
      el('div',{},pill('Reset the look',false,()=>{Object.assign(prefs,structuredClone(DEFAULTS));localStorage.removeItem('wall');save('prefs',prefs);applyPrefs();draw()}))));
}});
addPage('Look','Behaviour',{draw(){
  return grid('1fr 1fr',null,
    tile('Opening and the closed island','col',
      option('Language',select('Language',LANGUAGES,prefs.language,v=>setPref('language',v))),
      option('Opens on',pick('openOn',[['hover','Hover'],['click','Click'],['shortcut','Keys only']])),
      slide('Open wait','hoverDelay',0,1000,50,' ms'),slide('Close wait','closeDelay',100,1500,50,' ms'),
      option('In apps',pick('shrink',[['apps','Thin line'],['max','If maximised'],['off','Stay']])),
      option('At rest',pick('idle',[['clock','Clock'],['pill','Empty'],['hidden','Hidden']])),
      option('Date',pick('date',[['off','Off'],['weekday','Weekday'],['day','Day and month']])),
      option('Song title',onOff('title')),option('Lyrics line',onOff('closedLyrics')),
      words('Your words','message','Shown beside the clock'),
      words('Greeting','greeting','Instead of Good morning')),
    tile('Popups','col',
      option('Volume',onOff('popVolume')),option('Mute',onOff('popMute')),option('Caps Lock',onOff('popCaps')),option('Charger',onOff('popPower')),
      slide('Stays for','popupTime',2,12,1,' s'),
      el('h2',{},'Backup'),el('div',{class:'row'},pill('Export',true,exportAll),pill('Restore',false,restoreAll)),
      hint('Settings, to-dos, links, events and notes. Keys and clipboard stay out.')));
}});
addPage('Look','Tabs',{draw(){
  const names=ordered().filter(n=>n!=='Look');
  const move=(n,by)=>{const list=[...names],i=list.indexOf(n),j=i+by;if(j<0||j>=list.length)return;[list[i],list[j]]=[list[j],list[i]];setPref('order',list)};
  const toggle=(key,v)=>setPref(key,prefs[key].includes(v)?prefs[key].filter(y=>y!==v):[...prefs[key],v]);
  return grid('1fr 1.3fr',null,
    tile('Sections: switch and reorder','col',names.map(n=>el('div',{class:'line'},el('b',{class:'grow'},n),
      x('Move '+n+' up','\uE70E',()=>move(n,-1)),x('Move '+n+' down','\uE70D',()=>move(n,1)),
      pill(prefs.offRooms.includes(n)?'Off':'On',!prefs.offRooms.includes(n),()=>{if(n!=='Home')toggle('offRooms',n)})))),
    tile('Pages inside them','col',names.filter(n=>!prefs.offRooms.includes(n)).map(n=>el('div',{class:'row'},el('b',{style:'width:44px'},n),Object.keys(rooms[n]).map(p=>pill(p,!prefs.offPages.includes(n+'/'+p),()=>toggle('offPages',n+'/'+p)))))));
}});

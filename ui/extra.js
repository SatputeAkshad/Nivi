// Notifications, sound, video and document conversion, the dock's settings
// and updates.

// ---- Windows' notifications
let newest=0,cleared=load('cleared',0);
const ago=t=>{const s=(Date.now()-t)/1000;return s<60?'now':s<3600?Math.floor(s/60)+'m':s<86400?Math.floor(s/3600)+'h':Math.floor(s/86400)+'d'};
const notices=()=>(pc.notices||[]).filter(n=>n.id>cleared);
everyBeat.push(()=>{
  const list=pc.notices;if(!list?.length)return;
  const top=list[0].id;
  // The first look only notes where things stand.
  if(newest&&top>newest&&prefs.popNotices&&!isOpen()){const n=list[0];tell(n.app+': '+n.title+(n.body?' · '+n.body:''),false)}
  newest=Math.max(newest,top);
});
addPage('Home','Alerts',{watch:['notices'],draw(){
  const list=notices();
  return grid('1fr',null,tile(null,'col',
    el('div',{class:'between'},el('b',{},'Notifications'),el('div',{class:'row'},pill(prefs.popNotices?'Popups on':'Popups off',prefs.popNotices,()=>setPref('popNotices',!prefs.popNotices)),pill('Clear',false,()=>{cleared=list[0]?.id||cleared;save('cleared',cleared);draw()}))),
    el('div',{class:'list'},list.length?list.map(n=>el('div',{class:'item'},el('small',{},n.app),el('span',{title:n.title+' '+n.body},n.title+(n.body?' · '+n.body:'')),el('small',{},ago(n.at)))):hint(pc.notices?'Nothing new.':'Windows’ notification store could not be read.'))));
}});

// ---- sound, video and documents
let chosen=null,working='',done='';
addPage('Tools','Files',{watch:['files'],draw(){
  const shelf=(pc.files||[]).map((f,i)=>({...f,i})).filter(f=>!f.gone);
  const offer=async ask=>{try{const r=await call('convert_choose',ask);if(r){chosen=r;done=''}}catch(e){done=e.message}pinned=false;draw()};
  const make=async target=>{working=target;done='';draw();try{const r=await call('convert',{target});done='Saved to Downloads: '+r.file}catch(e){done=e.message}working='';tell(done,false);redraw()};
  return grid('1fr 1fr',null,
    tile('Pick a file','mint col',
      el('div',{},pill('Choose from this PC',true,()=>{pinned=true;offer({})})),
      el('div',{class:'soft'},shelf.length?'Or one from your shelf':'Files on your shelf show up here too.'),
      el('div',{class:'list'},shelf.slice(0,6).map(f=>item('\uE8A5',f.name,'',()=>offer({index:f.i})))),
      hint('Sound and video use Windows. Documents use your Microsoft Office. PDFs become pictures without it.')),
    tile('Turn it into','sky col',
      chosen?el('b',{class:'cut'},chosen.name):hint('Choose a file first.'),
      chosen?el('div',{class:'row'},chosen.targets.map(t=>pill(t.toUpperCase(),working===t,()=>make(t),{disabled:!!working}))):null,
      chosen&&!chosen.targets.length?hint('That kind of file can’t be converted.'):null,
      working?hint('Working… big videos take a while.'):hint(done)));
}});

// ---- the dock
let dockState={on:false,hide:false};
async function readDock(){try{dockState=await call('dock_get')}catch{}redraw()}
const dockSet=async change=>{dockState={...dockState,...change};draw();try{dockState=await call('dock_set',change)}catch{}redraw()};
addPage('Look','Dock',{enter:readDock,draw(){
  return grid('1fr 1fr',null,
    tile('Nivi’s dock','lilac col',
      option('Dock',el('div',{class:'row'},pill(dockState.on?'On':'Off',dockState.on,()=>dockSet({on:!dockState.on})))),
      option('Windows bar',el('div',{class:'row'},pill('Keep',!dockState.hide,()=>dockSet({hide:false})),pill('Hide',dockState.hide,()=>dockSet({hide:true})))),
      hint('The dock steps aside for full screen. Hiding only works while the dock is on. Turning the dock off, or quitting Nivi, brings Windows’ taskbar back.')),
    tile('Using it','col',
      hint('Click an app to open it or put it away. Right-click to pin, close or start a new window.'),
      hint('The buttons at the ends open Start, the desktop, quick switches and these settings.')));
}});

// ---- updates
let release={now:'',latest:null,newer:false},releaseNote='',releaseAt=0;
async function checkUpdate(loud){
  releaseAt=Date.now();releaseNote='Looking…';redraw();
  try{release=await call('update_check');releaseNote='';if(release.newer){if(prefs.autoInstall)return installUpdate();if(!loud)tell('Nivi '+release.latest+' is ready. Look → Updates.',false)}}catch(e){releaseNote=e.message}
  redraw();
}
async function installUpdate(){releaseNote='Downloading…';redraw();try{await call('update_install')}catch(e){releaseNote=e.message;redraw()}}
everyBeat.push(()=>{if(prefs.checkUpdates&&window.ipc&&pc.today&&Date.now()-releaseAt>6*3600000)checkUpdate()});
addPage('Look','Updates',{draw(){
  return grid('1fr 1fr',null,
    tile('Updates','peach col',
      el('b',{},'This is Nivi '+(release.now||'')),
      el('div',{},release.newer?'Version '+release.latest+' is ready.':release.latest?'You have the newest.':release.now?'Nothing has been released yet.':''),
      el('div',{class:'row'},pill('Look now',!release.newer,()=>checkUpdate(true)),release.newer?pill('Install and restart',true,installUpdate):null),
      hint(releaseNote)),
    tile('By itself','col',
      option('Look for them',onOff('checkUpdates')),
      option('Install them',onOff('autoInstall')),
      hint('Looks on GitHub every six hours. A download is used only if it matches GitHub’s fingerprint for it.')));
}});

"""Draws the README's pictures from the real pages with made-up content.

    python docs/mockups.py

Needs Microsoft Edge. Nothing from the PC it runs on goes into a picture.
"""
import functools
import http.server
import json
import os
import subprocess
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
UI = os.path.join(HERE, '..', 'ui')
OUT = os.path.join(HERE, 'pictures')
EDGE = [p for p in (
    r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',
    r'C:\Program Files\Microsoft\Edge\Application\msedge.exe') if os.path.exists(p)]

# name: (page, look, open)
SHOTS = {
    'home': ('Home/Today', {}, True),
    'closed': ('Home/Today', {'date': 'day'}, False),
    'music': ('Music/Player', {}, True),
    'search': ('Home/Search', {}, True),
    'clipboard': ('Stash/Clipboard', {}, True),
    'calendar': ('Time/Calendar', {}, True),
    'quick': ('PC/Quick', {}, True),
    'tasks': ('PC/Tasks', {}, True),
    'look': ('Look/Colours', {}, True),
    'shape': ('Look/Shape', {}, True),
    'alerts': ('Home/Alerts', {}, True),
    'files': ('Tools/Files', {}, True),
    'dockpage': ('Look/Dock', {}, True),
    'language': ('Home/Today', {'language': 'hi'}, True),
}

MOCK = r'''<script>
localStorage.clear();
localStorage.setItem('crisp', 'true'); localStorage.setItem('ios', 'true');
localStorage.setItem('prefs', JSON.stringify(Object.assign({follow:false, shrink:'off'}, LOOK)));
localStorage.setItem('city', JSON.stringify({name:'Pune', lat:18.52, lon:73.86}));
const replies = {
  dock_get: {on:true, hide:true},
  search: {apps:[{name:'Calculator',at:0},{name:'Notepad',at:1},{name:'Paint',at:2},{name:'Photos',at:3}], files:[{name:'holiday-plan.pdf',at:4}]},
  switches: {radios:[{name:'Wi-Fi',on:true},{name:'Bluetooth',on:false}], brightness:70},
  tasks: [['browser',6.2,1480],['music',2.1,420],['editor',1.4,610],['chat',0.6,380],['terminal',0.2,120],['photos',0,90]].map(([name,cpu,memory])=>({name,cpu,memory,kept:false}))
};
window.ipc = {postMessage(text){const m=JSON.parse(text); if(m.id) setTimeout(()=>window.reply(m.id, replies[m.cmd]?{ok:true,value:replies[m.cmd]}:{ok:false,error:''}), 10)}};
</script>'''

DRIVE = r'''<script>
addEventListener('load', () => {
  const sample = {notices:[{id:2,app:'Calendar',title:'Team call',body:'Starts in 10 minutes',at:Date.now()-120000},{id:1,app:'Mail',title:'Sample sender',body:'Your order has shipped',at:Date.now()-7200000}],
    music:{title:'Evening Drive', artist:'The Sample Band', playing:true, position:74, length:212, art:"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='64' height='64'%3E%3Cdefs%3E%3ClinearGradient id='g' x2='1' y2='1'%3E%3Cstop stop-color='%23ff375f'/%3E%3Cstop offset='1' stop-color='%23ffd60a'/%3E%3C/linearGradient%3E%3C/defs%3E%3Crect width='64' height='64' fill='url(%23g)'/%3E%3C/svg%3E"},
    volume:55, clips:[{id:1,pinned:true,text:'Meet at 6 by the library'},{id:2,pinned:false,text:'https://example.com/recipe'},{id:3,pinned:false,text:'Buy milk and bread'}],
    cpu:18, memory:47, disk:58, free:212, battery:86, network:'Home Wi-Fi', screen:{}, today:dayKey(), sound:null, lamp:0, full:false, shelf:0, files:[], beam:null,
    agents:{sessions:[],asks:[],alerts:0}, connected:false, keys:[], startup:true, muted:false, micMuted:false, caps:false, charging:false};
  const [room, page] = PAGE.split('/');
  update(sample);
  // The glass needs something behind it: the same wallpaper as the page's.
  const wall = document.createElement('canvas'), g = wall.getContext('2d');
  wall.width = Math.max(innerWidth, 800); wall.height = Math.max(innerHeight, 90);
  g.fillStyle = '#1b1533'; g.fillRect(0, 0, wall.width, wall.height);
  for (const [x, y, colour] of [[.18, .2, '#7c5cff'], [.85, .75, '#ff7a8a']]) {
    const r = Math.hypot(wall.width, wall.height) * .55, fade = g.createRadialGradient(x * wall.width, y * wall.height, 0, x * wall.width, y * wall.height, r);
    fade.addColorStop(0, colour); fade.addColorStop(1, colour + '00'); g.fillStyle = fade; g.fillRect(0, 0, wall.width, wall.height);
  }
  if (gl) {
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, wall);
    gl.generateMipmap(gl.TEXTURE_2D);
    behindBox = [0, 0, wall.width, wall.height]; island().classList.add('lit'); followIsland(); setTimeout(paintGlass, 600); setTimeout(paintGlass, 1500);
  }
  if (OPEN) { pinned = true; openUp(); setTimeout(() => go(room, page), 150); }
});
</script>
<style>
body{background:radial-gradient(at 18% 20%,#7c5cff 0,transparent 55%),radial-gradient(at 85% 75%,#ff7a8a 0,transparent 55%),#1b1533;padding-top:14px}
*{transition:none!important;animation:none!important}
</style>'''


DOCK = r"""<script>
const art = (colour, letter) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" rx="8" fill="${colour}"/><text x="16" y="22" font-family="Segoe UI" font-size="16" font-weight="700" fill="#fff" text-anchor="middle">${letter}</text></svg>`);
dock({battery: 86, colours: {'--paper':'#000', '--ink':'#fff', '--accent':'#0a84ff'}, apps: [['Files','#f5a623'],['Browser','#2f80ed'],['Editor','#7c5cff'],['Music','#1db954'],['Chat','#ff5c7a']].map(([name, colour], i) =>
  ({name, path: name, icon: art(colour, name[0]), pinned: i < 2, active: i === 1, windows: i ? [{h: i, title: name}] : []}))});
</script>
<style>body{background:radial-gradient(at 18% 20%,#7c5cff 0,transparent 55%),radial-gradient(at 85% 75%,#ff7a8a 0,transparent 55%),#1b1533;align-items:center}#dock{margin:0}</style>"""


def shoot(profile, name, size, address):
    picture = os.path.join(OUT, name + '.png')
    subprocess.run([EDGE[0], '--headless=new', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--hide-scrollbars', '--no-first-run',
                    f'--user-data-dir={profile}', f'--window-size={size}', '--force-device-scale-factor=1.5',
                    '--virtual-time-budget=6000', f'--screenshot={picture}', address], capture_output=True, timeout=90)
    print(name, os.path.getsize(picture) if os.path.exists(picture) else 'MISSING')


class Pages(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        path, _, name = self.path.partition('?')
        if path != '/' or name not in SHOTS:
            return super().do_GET()
        page, look, opened = SHOTS[name]
        with open(os.path.join(UI, 'index.html'), encoding='utf-8') as f:
            html = f.read()
        mock = MOCK.replace('LOOK', json.dumps(look))
        drive = DRIVE.replace('PAGE', json.dumps(page)).replace('OPEN', json.dumps(opened))
        html = html.replace('<script src="core.js">', mock + '<script src="core.js">').replace('</body>', drive + '</body>')
        body = html.encode('utf-8')
        self.send_response(200)
        self.send_header('Content-Type', 'text/html; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    os.makedirs(OUT, exist_ok=True)
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(Pages, directory=UI))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        for name, (_, _, opened) in SHOTS.items():
            size = '800,440' if opened else '800,90'
            shoot(profile, name, size, f'http://127.0.0.1:{server.server_port}/?{name}')
        with open(os.path.join(UI, 'dock.html'), encoding='utf-8') as f:
            html = f.read().replace('</body>', DOCK + '</body>')
        page = os.path.join(profile, 'dock.html')
        with open(page, 'w', encoding='utf-8') as f:
            f.write(html)
        shoot(profile, 'dock', '600,100', 'file:///' + page.replace(os.sep, '/'))
    server.shutdown()


if __name__ == '__main__':
    main()

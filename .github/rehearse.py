# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial
"""Only for fresh hosted runners. Keys, users and traffic are disposable."""
import base64, hashlib, http.server, json, os, pathlib, shutil, ssl, subprocess
import sys, threading, time, traceback

P = pathlib.Path
def run(args, **kwargs):
    print('running',args[0],flush=True)
    kwargs.setdefault('timeout',35)
    return subprocess.run(args,**kwargs)
mac = sys.platform == 'darwin'
win = sys.platform == 'win32'
linux = sys.platform == 'linux'
out = P('evidence')
out.mkdir(exist_ok=True)
assets = P('new/src/native/target/packages')
bundle = P('old/src/tauri/src-tauri/target/release/bundle')
url = 'https://localhost:18443'
stage = 'seed'
events = []
failed = []
def check(label, ok):
    print('PASS' if ok else 'FAIL', stage, label)
    if not ok:
        failed.append((stage, label))

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else None

def wait(test, seconds=25):
    for _ in range(seconds * 2):
        if test():
            return True
        time.sleep(.5)
    return False

def serve():
    feed = json.loads((assets/'latest-tauri.json').read_text())
    record = next(iter(feed['platforms'].values()))
    package = assets/P(record['url']).name
    assert package.name.startswith('AgentRQ-Tauri-1.2.0-')
    if win:
        assert digest(package) == digest(assets/'AgentRQ-1.2.0-x64.exe')
    class Server(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass
        def do_GET(self):
            port = self.server.server_port
            who = 'Alex' if port == 18091 else 'Drew'
            signed = 'at='+who in self.headers.get('Cookie','')
            key = (stage, port, self.path, signed)
            if key not in events:
                print('request', *key)
            events.append(key)
            status, data = 200, {}
            if self.path == '/latest-tauri.json':
                data = json.loads(json.dumps(feed))
                entry = next(iter(data['platforms'].values()))
                if stage in ('seed','rollback','idle'):
                    status = 204
                elif stage == 'next':
                    data['version'] = '1.2.1'
                    entry['url'] = entry['url'].replace('1.2.0','1.2.1').replace('AgentRQ-Tauri-', 'AgentRQ-')
                else:
                    entry['url'] = url+'/payload'
                    if stage == 'wrong':
                        lines = base64.b64decode(entry['signature']).splitlines()
                        sig = bytearray(base64.b64decode(lines[1]))
                        sig[-1] ^= 1
                        lines[1] = base64.b64encode(sig)
                        entry['signature'] = base64.b64encode(b'\n'.join(lines)+b'\n').decode()
            elif self.path == '/payload':
                self.send_response(200)
                self.send_header('Content-Length',str(package.stat().st_size))
                self.end_headers()
                with package.open('rb') as f:
                    if stage == 'broken':
                        self.wfile.write(f.read(4096))
                    else:
                        shutil.copyfileobj(f, self.wfile)
                events.append((stage,port,'sent',False))
                return
            elif self.path.endswith('/auth/user'):
                if not signed and stage != 'seed':
                    status = 401
                else:
                    data = dict(id=who,name=who,email=who+'@example.invalid',picture='')
            elif self.path.endswith('/auth/config'):
                data = {'passwordEnabled':True}
            elif port == 18443:
                status = 404
            body = json.dumps(data).encode() if status != 204 else b''
            self.send_response(status)
            if stage == 'seed' and port != 18443:
                self.send_header('Set-Cookie','at='+who+'; HttpOnly; Path=/; Max-Age=86400')
            self.send_header('Content-Type','application/json')
            self.send_header('Content-Length',str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        do_POST = do_GET
    for port in [18443,18091,18092]:
        server = http.server.ThreadingHTTPServer(('127.0.0.1',port),Server)
        if port == 18443:
            ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx.load_cert_chain('leaf.pem','leaf.key')
            server.socket = ctx.wrap_socket(server.socket, server_side=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()

def certs():
    # Some Mac images put LibreSSL first. Use the runner's OpenSSL 3 if present.
    cli = next((p for p in ('/opt/homebrew/opt/openssl@3/bin/openssl',
                            '/usr/local/opt/openssl@3/bin/openssl') if mac and P(p).is_file()), 'openssl')
    def openssl(args):
        run([cli,*args.split()], check=True, stderr=None)
    openssl('req -new -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.crt -days 2 -subj /CN=RehearsalCA -addext basicConstraints=critical,CA:TRUE')
    openssl('req -new -newkey rsa:2048 -nodes -keyout leaf.key -out leaf.csr -subj /CN=localhost')
    P('ext').write_text('subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n')
    openssl('x509 -req -in leaf.csr -CA ca.crt -CAkey ca.key -CAcreateserial -out leaf.pem -days 1 -extfile ext')
    if mac:
        run(['sudo','security','add-trusted-cert','-d','-r','trustRoot','-k','/Library/Keychains/System.keychain','ca.crt'],check=True)
    if win:
        # A user-root import can block behind a Windows consent dialog.
        # This is the disposable hosted VM's temporary local trust store.
        assert os.environ.get('RUNNER_ENVIRONMENT') == 'github-hosted'
        run(['certutil','-f','-addstore','Root','ca.crt'],check=True)

def seed(base):
    base.mkdir(parents=True,exist_ok=True)
    profiles = [dict(id=name.lower(),label=name,partition='persist:profile-'+name.lower(),
        serverUrl='http://127.0.0.1:'+str(port),mutedWorkspaces=['quiet'],
        account=dict(name=name,email=name+'@example.invalid',picture=''))
        for name,port in [('Alex',18091),('Drew',18092)]]
    (base/'agentrq-desktop.json').write_text(json.dumps(dict(version=3,profiles=profiles,activeProfileId='drew')))
    (base/'agentrq-window.json').write_text(json.dumps(dict(width=944,height=666,x=20,y=30,maximized=False)))

def inspect(base):
    for path in list(base.glob('agentrq-*.json')):
        print(stage,path.name,path.read_text()[:1600])
    cfg = base/'agentrq-desktop.json'
    if cfg.exists():
        data = json.loads(cfg.read_text())
        check('both labels, servers and active profile',data['activeProfileId']=='drew' and
            [(p['label'],p['serverUrl']) for p in data['profiles']]==[('Alex','http://127.0.0.1:18091'),('Drew','http://127.0.0.1:18092')])
    else:
        check('profile store',False)

def shot():
    if mac:
        try:
            run(['screencapture','-x',out/(stage+'.png')], timeout=10)
        except subprocess.TimeoutExpired:
            print('screencapture unavailable on this runner')
    elif win:
        run(['powershell','-NoProfile','-Command',"""Add-Type -AssemblyName System.Windows.Forms
$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds
$i=New-Object Drawing.Bitmap $b.Width,$b.Height
$g=[Drawing.Graphics]::FromImage($i)
$g.CopyFromScreen(0,0,0,0,$b.Size)
$i.Save((Join-Path $pwd 'evidence/STAGE.png'),[Drawing.Imaging.ImageFormat]::Png)
""".replace('STAGE',stage)])
    else:
        run(['import','-window','root',out/(stage+'.png')])

def script(path, asset, target):
    # Redirect only the API and icon base URLs to a local release fixture.
    fixture = P('fixture').resolve()
    fixture.mkdir(exist_ok=True)
    file = fixture/asset.name
    shutil.copyfile(asset,file)
    (fixture/'latest').write_text(json.dumps(dict(tag_name='v1.2.0',assets=[dict(content_type='application/octet-stream',
        digest='sha256:'+digest(file),browser_download_url=file.as_uri())])))
    icons = fixture/'v1.2.0/src/native/bundle/icons'
    if not icons.exists():
        shutil.copytree('new/src/native/bundle/icons',icons)
    source = path.read_text().replace('https://api.github.com/repos/$REPO/releases',fixture.as_uri()).replace('https://raw.githubusercontent.com/$REPO',fixture.as_uri())
    return run(['sh','-s','--','--dir',str(target)],input=source,text=True,timeout=150).returncode == 0

def desktop():
    global stage
    assert os.environ.get('GITHUB_ACTIONS')=='true' and (mac or win)
    home = P.home()
    support = home/'Library/Application Support' if mac else P(os.environ['APPDATA'])
    local = support if mac else P(os.environ['LOCALAPPDATA'])
    prev = support/'com.agentrq.desktop.tauri'
    native = local/'agentrq-native'
    dest = P('installed').resolve()
    dest.mkdir()
    app = dest/'AgentRQ.app'
    exe = app/'Contents/MacOS/agentrq-tauri' if mac else local/'AgentRQ/agentrq-tauri.exe'
    assert not prev.exists() and not native.exists() and not exe.exists()
    def install():
        print('install',stage,flush=True)
        if mac:
            run(['ditto',bundle/'macos/AgentRQ.app',app],check=True)
        else:
            run([next(bundle.glob('nsis/*-setup.exe')).resolve(),'/S'],timeout=150,check=True)
    def launch():
        return subprocess.Popen([exe],stdout=log,stderr=subprocess.STDOUT)
    def close(p):
        if p.poll() is None:
            if mac:
                try:
                    run(['osascript','-e','tell application id "com.agentrq.desktop.tauri" to quit'],timeout=15)
                except subprocess.TimeoutExpired:
                    print('quit event timed out')
            else:
                run(['powershell','-NoProfile','-Command',f'(Get-Process -Id {p.pid}).CloseMainWindow()'])
        check('old process exited',wait(lambda:p.poll() is not None,15))
        if p.poll() is None:
            p.terminate()
            p.wait(10)
    def identity():
        if mac:
            run(['codesign','--verify','--deep','--strict',app])
            run(['plutil','-p',app/'Contents/Info.plist'])
            print('launch agents',list((home/'Library/LaunchAgents').glob('*agentrq*')))
            run(['pgrep','-fl','agentrq-tauri'])
        else:
            run(['powershell','-NoProfile','-Command',r"""
Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* | Where-Object DisplayName -like 'AgentRQ*' | Format-List DisplayName,DisplayIcon,DisplayVersion,InstallLocation
Get-ItemProperty HKCU:\Software\Classes\agentrq-tauri\shell\open\command
Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run | Select-Object *agentrq*
Get-Process -Name agentrq-tauri -ErrorAction Ignore | Select-Object Id,Path,MainWindowTitle
"""])
    certs()
    serve()
    if win:
        run(['curl.exe','--fail','--max-time','8',url+'/latest-tauri.json'])
        events.clear()
    seed(prev)
    install()
    identity()
    old = digest(exe)
    assert old
    log = (out/'app.log').open('wb')
    for stage in ('seed','wrong','broken','valid'):
        print('launch',stage,exe,flush=True)
        p = launch()
        want = '/latest-tauri.json' if stage=='seed' else 'sent'
        check('feed or package received',wait(lambda:(stage,18443,want,False) in events))
        time.sleep(10)
        check('running',p.poll() is None)
        shot()
        inspect(prev)
        if stage=='valid':
            before = digest(prev/'agentrq-desktop.json')
        close(p)
        if stage!='valid':
            time.sleep(3)
            check('unchanged executable',digest(exe)==old)
    stage = 'next'
    def replaced():
        try:
            return exe.is_file() and digest(exe) not in (None,old)
        except OSError:
            return False
    changed = wait(replaced,65)
    check('replaced executable',changed)
    time.sleep(7)
    identity()
    if not changed and win:
        print('check direct NSIS migration separately')
        run([next(assets.glob('AgentRQ-1.2.0-*.exe')).resolve(),'/S'],timeout=150,check=True)
        changed = digest(exe) not in (None,old)
        check('manual NSIS replacement',changed)
        identity()
    if changed:
        if not any(e[0]=='next' for e in events):
            print('launching installed replacement explicitly')
            p = launch()
        check('next feed request',wait(lambda:('next',18443,'/latest-tauri.json',False) in events))
        time.sleep(7)
        shot()
        inspect(native)
        check('old profile file untouched',digest(prev/'agentrq-desktop.json')==before)
        if p.poll() is None:
            close(p)
        elif win:
            run(['powershell','-Command','Get-Process agentrq-tauri | ForEach-Object { $_.CloseMainWindow() }'])
        time.sleep(5)
        if win:
            run(['powershell','-Command','Get-Process agentrq-tauri -ErrorAction Ignore | Stop-Process'])
    stage = 'rollback'
    if changed:
        if mac:
            # A Finder replacement swaps the whole application bundle.
            app.rename(dest/'previous-test-build')
        install()
    check('restored executable',digest(exe)==old)
    if digest(exe)==old:
        p = launch()
        time.sleep(12)
        inspect(prev)
        shot()
        check('old session used',any(e[0]=='rollback' and e[3] for e in events))
        close(p)
    if mac:
        dmg = next(assets.glob('*.dmg'))
        stage = 'over'
        check('install.sh over old',script(P('new/install.sh'),dmg,dest))
        identity()
        stage = 'fresh'
        check('fresh install.sh',script(P('new/install.sh'),dmg,dest/'fresh'))
    print('failures',failed)
    if failed:
        sys.exit(1)

if __name__ == '__main__':
    desktop()

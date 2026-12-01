#!/usr/bin/env python3
"""Runs only inside the manager's isolated container."""
import json, os, signal, subprocess, threading, time, urllib.request
from pathlib import Path

os.makedirs('/tmp/home', exist_ok=True)
os.makedirs('/tmp/work', exist_ok=True)
os.makedirs('/tmp/physics', exist_ok=True)
os.symlink('/usr/lib/x86_64-linux-gnu/gz-physics-7/engine-plugins/libgz-physics7-dartsim-plugin.so.7', '/tmp/physics/libgz-physics-dartsim-plugin.so')
env = os.environ.copy()
env.update(HOME='/tmp/home', PATH='/opt/firescene-assets/bin:/usr/bin:/bin', HEADLESS='1', PX4_SIM_MODEL='gz_x500', PX4_GZ_MODELS='/opt/firescene-assets/models', PX4_GZ_WORLDS='/opt/firescene-assets/worlds', GZ_SIM_RESOURCE_PATH='/opt/firescene-assets/models:/opt/firescene-assets/worlds', GZ_SIM_SYSTEM_PLUGIN_PATH='/opt/firescene-assets/gz_plugins', GZ_SIM_SERVER_CONFIG_PATH='/opt/firescene-assets/server.config', GZ_SIM_PHYSICS_ENGINE_PATH='/tmp/physics', GZ_IP='127.0.0.1', DISPLAY=':99', LIBGL_ALWAYS_SOFTWARE='1')
children = []
def launch(args, log, **kwargs):
    p = subprocess.Popen(args, stdout=open(log, 'w'), stderr=subprocess.STDOUT, env=env, start_new_session=True, **kwargs)
    children.append(p)
    return p
def request(method, path, data=None):
    req = urllib.request.Request('http://127.0.0.1:4444'+path, data=None if data is None else json.dumps(data).encode(), method=method, headers={'Content-Type':'application/json'})
    with urllib.request.urlopen(req, timeout=15) as response:
        return json.load(response)['value']
def wait_for(test, timeout, label):
    end = time.monotonic()+timeout
    while time.monotonic()<end:
        if test(): return
        time.sleep(.5)
    raise RuntimeError(label+' timed out')
def processes():
    found = {}
    for entry in Path('/proc').iterdir():
        if not entry.name.isdigit(): continue
        try:
            stat = (entry / 'stat').read_text()
            fields = stat[stat.rfind(')') + 2:].split()
            found[int(entry.name)] = (fields[0], int(fields[2]), fields[19], (entry / 'cmdline').read_bytes())
        except (FileNotFoundError, ProcessLookupError):
            continue
    return found

def find_process(prefix, group):
    matches = [(pid, info[2]) for pid, info in processes().items()
               if info[1] == group and info[0] != 'Z' and info[3].startswith(prefix)]
    if len(matches) != 1:
        raise RuntimeError(f'expected one {prefix!r} process in group {group}, got {len(matches)}')
    return matches[0]

def alive(identity):
    info = processes().get(identity[0])
    return info is not None and info[0] != 'Z' and info[2] == identity[1]

def process_state(pid):
    info = processes().get(pid)
    if info is None or info[0] == 'Z': return 'EXITED'
    if info[0] in ('T', 't'): return 'STOPPED'
    return 'RUNNING'

def stop_group(p):
    try: os.killpg(p.pid, signal.SIGINT)
    except ProcessLookupError: pass
    try: p.wait(timeout=15)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL); p.wait()
    # Waiting for the leader does not reap or prove exit of its descendants.
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        members = {pid: info[0] for pid, info in processes().items() if info[1] == p.pid}
        if not members: return []
        time.sleep(.2)
    return [f'{pid}:{state}' for pid, state in members.items()]
def log_has(path, text):
    return Path(path).exists() and text in Path(path).read_text(errors='replace')
result = {'ready': False}
px4 = None
run_id = os.environ.get('FIRESCENE_SITL_RUN_ID', '')
lease_stop = threading.Event()
lease_thread = None
def write_lease(healthy):
    try:
        temp = Path('/tmp/firescene-managed-lease.tmp')
        temp.write_text(json.dumps({'run_id': run_id, 'monotonic': time.monotonic(), 'healthy': healthy}))
        temp.replace('/tmp/firescene-managed-lease.json')
    except OSError:
        pass  # a missing or expired lease is rejected by the receiver
def lease_loop(px4_process, gazebo_identity):
    while not lease_stop.is_set():
        healthy = (bool(run_id) and px4_process.poll() is None and
                   process_state(px4_process.pid) == 'RUNNING' and alive(gazebo_identity) and
                   process_state(gazebo_identity[0]) == 'RUNNING')
        write_lease(healthy)
        if not healthy: return
        lease_stop.wait(0.5)
def publish(phase, px4_state='UNKNOWN', gazebo_state='UNKNOWN', connection=None):
    # Diagnostic observations only. No assertion here grants control authority.
    sample = {'run_id': run_id, 'sample_monotonic': time.monotonic(),
              'phase': phase, 'preflight': os.environ.get('FIRESCENE_SITL_PREFLIGHT', 'UNKNOWN'),
              'px4': px4_state, 'gazebo': gazebo_state, 'connection': connection}
    try:
        temp = Path('/tmp/runtime-status.tmp')
        temp.write_text(json.dumps(sample))
        temp.replace('/tmp/runtime-status.json')
    except OSError:
        # Diagnostic persistence must never prevent managed cleanup.
        pass
publish('STARTING')
try:
    # The app uses this only to detect loss/replacement of this process; these
    # environment values are not authentication or control authorization.
    self_stat = Path('/proc/self/stat').read_text()
    env['FIRESCENE_SITL_SUPERVISOR_PID'] = str(os.getpid())
    env['FIRESCENE_SITL_SUPERVISOR_START'] = self_stat[self_stat.rfind(')') + 2:].split()[19]
    server = launch(['python3','-m','http.server','1420','--bind','127.0.0.1','--directory','/tmp/frontend'], '/tmp/frontend.log')
    display = launch(['Xvfb',':99','-screen','0','1920x1080x24'], '/tmp/xvfb.log')
    driver = launch(['/tmp/tauri-driver','--native-driver','/usr/bin/WebKitWebDriver'], '/tmp/driver.log')
    px4 = launch(['/opt/firescene-assets/bin/px4','-d','/opt/firescene-assets/etc'], '/tmp/px4.log', cwd='/tmp/work')
    wait_for(lambda: log_has('/tmp/px4.log','Startup script returned successfully') or px4.poll() is not None, 100, 'PX4 startup')
    if px4.poll() is not None: raise RuntimeError('PX4 exited during startup')
    wait_for(lambda: log_has('/tmp/px4.log','x500_0') and log_has('/tmp/px4.log','gz_bridge'), 30, 'x500 and bridge')
    time.sleep(3)
    gazebo = find_process(b'gz sim ', px4.pid)
    write_lease(bool(run_id) and px4.poll() is None and alive(gazebo))
    lease_thread = threading.Thread(target=lease_loop, args=(px4, gazebo), daemon=True)
    lease_thread.start()
    sid = request('POST','/session',{'capabilities':{'alwaysMatch':{'browserName':'wry','tauri:options':{'application':'/tmp/firescene-gcs'}}}})['sessionId']
    Path('/tmp/webdriver-session').write_text(sid)
    def js(script, asynchronous=False):
        return request('POST','/session/'+sid+'/execute/'+('async' if asynchronous else 'sync'),{'script':script,'args':[]})
    time.sleep(10)
    for label in ['건너뛰기','시스템 설정','시뮬레이션 수신 시작']:
        js("const b=[...document.querySelectorAll('button')].find(e=>e.textContent.trim()===%s);if(b)b.click();return !!b" % json.dumps(label, ensure_ascii=False))
        time.sleep(2)
    js("const done=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke('connect_simulation').then(()=>done('ok')).catch(e=>done(String(e)))", True)
    def read_connection():
        state=js("const done=arguments[arguments.length-1];window.__TAURI_INTERNALS__.invoke('connection_status').then(done).catch(e=>done({error:String(e)}))",True)
        Path('/tmp/status.json').write_text(json.dumps(state,ensure_ascii=False,indent=2))
        return state
    def received():
        state=read_connection()
        names={x.get('name') for x in state.get('telemetry',{}).get('inspector',[]) if x.get('status')=='LIVE'}
        return state.get('phase')=='CONNECTED' and 'HEARTBEAT' in names and bool(names & {'SYS_STATUS','ATTITUDE','GLOBAL_POSITION_INT'})
    wait_for(received, 45, 'FireScene telemetry')
    app = find_process(b'/tmp/firescene-gcs', driver.pid)
    result['processes'] = {'gazebo': gazebo[0], 'firescene': app[0], 'groups': [p.pid for p in children]}
    result['ready'] = True
    Path('/tmp/ready.json').write_text(json.dumps(result))
    while True:
        px4_running = px4.poll() is None
        gazebo_running = alive(gazebo)
        if not px4_running or not gazebo_running or any(p.poll() is not None for p in children):
            publish('FAILED', 'RUNNING' if px4_running else 'EXITED', 'RUNNING' if gazebo_running else 'EXITED')
            lease_stop.set()
            if lease_thread is not None: lease_thread.join()
            write_lease(False)
            # Capture the app's own transition, when its existing WebDriver remains available.
            try:
                def disconnected():
                    state = read_connection()
                    if state.get('phase') != 'CONNECTION_LOST': return False
                    Path('/tmp/lifecycle-disconnect.json').write_text(json.dumps(state, ensure_ascii=False, indent=2))
                    return True
                wait_for(disconnected, 4, 'application lifecycle invalidation')
            except Exception:
                pass  # cleanup must proceed even when the app is unavailable
            raise RuntimeError('managed process exited unexpectedly')
        if not alive(app): raise RuntimeError('FireScene exited unexpectedly')
        if Path('/tmp/stop-request').exists():
            publish('STOPPING', 'RUNNING', 'RUNNING')
            break
        state = read_connection()
        session = state.get('safety', {}).get('session')
        connection = {'phase': state.get('phase', 'UNKNOWN'), 'source': state.get('source', 'UNKNOWN'),
                      'session': session if isinstance(session, int) and session > 0 else None}
        publish('RUNNING', process_state(px4.pid), process_state(gazebo[0]), connection)
        time.sleep(1)
except Exception as exc:
    result['error'] = str(exc)
    Path('/tmp/error.json').write_text(json.dumps(result))
finally:
    lease_stop.set()
    if lease_thread is not None: lease_thread.join()
    write_lease(False)
    publish('STOPPING')
    # Close GUI before simulator, then allow PX4 to flush ULog before Gazebo.
    result['remaining_groups'] = {}
    for p in reversed(children):
        if p is not px4:
            members = stop_group(p)
            if members: result['remaining_groups'][str(p.pid)] = members
    if px4 and px4.poll() is None:
        try:
            shutdown=subprocess.run(['/opt/firescene-assets/bin/px4-shutdown'],env=env,capture_output=True,text=True,timeout=15)
            result['shutdown_client_exit']=shutdown.returncode
            result['shutdown_client_output']=shutdown.stdout+shutdown.stderr
            px4.wait(timeout=20)
        except (subprocess.TimeoutExpired, OSError) as exc: result['shutdown_error']=str(exc)
    if px4:
        result['px4_exit_before_group_cleanup']=px4.poll()
        members = stop_group(px4)
        if members: result['remaining_groups'][str(px4.pid)] = members
        result['px4_exit']=px4.returncode
    Path('/tmp/gazebo.log').write_text('Gazebo output is included in px4.log\n')
    Path('/tmp/firescene.log').write_text(Path('/tmp/driver.log').read_text(errors='replace') if Path('/tmp/driver.log').exists() else '')
    Path('/tmp/shutdown.json').write_text(json.dumps(result,indent=2))
    publish('EXITED')

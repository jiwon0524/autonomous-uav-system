import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const html = readFileSync('public/vworld-3d.html', 'utf8');
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(m => m[1]);
function storage(initial = {}) { const values = new Map(Object.entries(initial)); return { getItem: key => values.get(key) || null, setItem: (key,value) => values.set(key,value), removeItem: key => values.delete(key) }; }

test('SDK loader requires HTTPS and does not modify the official initializer', () => {
  assert.equal(scripts.length, 2);
  let output = '';
  const run = (protocol, key) => { output=''; vm.runInNewContext(scripts[0], {location:{protocol},sessionStorage:storage({'firescene-vworld-key':key}),document:{write:s=>{output+=s}}}); return output; };
  assert.equal(run('tauri:', 'TEST-KEY'), '');
  assert.equal(run('https:', '<bad>'), '');
  const markup=run('https:', 'TEST-KEY');
  assert.match(markup, /^<script src="https:\/\/map\.vworld\.kr\/js\/webglMapInit\.js\.do\?version=3\.0&apiKey=TEST-KEY"><\/script>$/);
  assert.ok(!markup.includes('domain='));
});

test('3D page makes no success claim without SDK and uses supplied coordinates with a mock SDK', () => {
  function run(mockSdk) {
    const elements = Object.fromEntries(['status','setup','key','save','clear'].map(id=>[id,{textContent:'',hidden:false,value:''}]));
    const buttons = ['north','south','east','west','top','reset'].map(view=>({dataset:{view},addEventListener:(_,fn)=>{buttons.find(b=>b.dataset.view===view).click=fn}}));
    const controls = ['zoom-in','zoom-out','rotate-left','rotate-right','tilt-up','tilt-down'].map(control=>({dataset:{control},addEventListener:(_,fn)=>{controls.find(b=>b.dataset.control===control).click=fn}}));
    const calls=[],timers=[];
    const context={ window:{addEventListener(){},setTimeout:fn=>{timers.push(fn);return 1},clearTimeout(){}}, location:{protocol:'https:',hash:'#lon=127.1&lat=37.2&radius=100',reload(){}}, sessionStorage:storage({'firescene-vworld-key':'TEST-KEY'}), URLSearchParams, document:{getElementById:id=>elements[id],querySelectorAll:selector=>selector==='[data-view]'?buttons:controls} };
    if (mockSdk) {
      context.vw={Map:class {setOption(v){calls.push(['options',v])} start(){calls.push(['start'])}},CameraPosition:class {constructor(pos,dir){this.pos=pos;this.dir=dir}},CoordZ:class {constructor(lon,lat,z){Object.assign(this,{lon,lat,z})}},Direction:class {constructor(heading,pitch,roll){Object.assign(this,{heading,pitch,roll})}}};
      context.ws3d={viewer:{camera:{cancelFlight:()=>calls.push(['cancelFlight']),flyTo:arg=>calls.push(['flyTo',arg]),positionCartographic:{height:900},pitch:-1,heading:1,setView:v=>calls.push(['setView',v]),zoomIn:v=>calls.push(['zoomIn',v]),zoomOut:v=>calls.push(['zoomOut',v]),lookLeft:v=>calls.push(['lookLeft',v]),lookRight:v=>calls.push(['lookRight',v]),lookUp:v=>calls.push(['lookUp',v]),lookDown:v=>calls.push(['lookDown',v])},entities:{add:arg=>calls.push(['entity',arg])}}};
      context.Cesium={Cartesian3:{fromDegrees:(...v)=>v},Math:{toRadians:n=>n*Math.PI/180},HeightReference:{CLAMP_TO_GROUND:'ground'},Color:{fromCssColorString:value=>({value,withAlpha:alpha=>({value,alpha})})}};
    }
    vm.runInNewContext(scripts[1],context); return {elements,buttons,controls,calls,context,timers};
  }
  assert.match(run(false).elements.status.textContent,/실패/);
  const timedOut=run(true);
  timedOut.timers[0]();
  assert.match(timedOut.elements.status.textContent,/시간 초과/);
  const failed=run(true);
  failed.context.ws3d.viewer.entities.add=()=>{throw Error('failed')};
  failed.context.vw.ws3dInitCallBack();
  assert.match(failed.elements.status.textContent,/반경 표시 실패/);
  const result=run(true);
  assert.match(result.elements.status.textContent,/수신 여부는 확인 필요/);
  assert.equal(result.calls[0][1].initPosition.pos.lon,127.1);
  assert.equal(result.calls[0][1].initPosition.pos.lat,37.2);
  result.context.vw.ws3dInitCallBack();
  result.timers[1]();
  assert.ok(result.calls.some(c=>c[0]==='cancelFlight'));
  const initial=result.calls.find(c=>c[0]==='flyTo')[1];
  assert.deepEqual(Array.from(initial.destination),[127.1,37.2,900]);
  assert.equal(initial.orientation.pitch,-Math.PI/2);
  const entity=result.calls.find(c=>c[0]==='entity')[1];
  assert.equal(entity.ellipse.semiMajorAxis,100);
  assert.equal(entity.ellipse.semiMinorAxis,100);
  assert.deepEqual(Array.from(entity.position),[127.1,37.2]);
  assert.match(result.elements.status.textContent,/수신 여부 미확인/);
  result.context.vw.ws3dInitCallBack();
  assert.equal(result.calls.filter(c=>c[0]==='entity').length,1);
  for (const [control,method] of [['zoom-in','zoomIn'],['zoom-out','zoomOut'],['tilt-up','lookUp'],['tilt-down','lookDown']]) {
    result.controls.find(b=>b.dataset.control===control).click();
    assert.equal(result.calls.at(-1)[0],method);
    assert.ok(result.calls.at(-1)[1]>0);
  }
  for (const control of ['rotate-left','rotate-right']) { result.controls.find(b=>b.dataset.control===control).click(); assert.equal(result.calls.at(-1)[0],'setView'); assert.equal(result.calls.at(-1)[1].orientation.pitch,-1); }
  result.buttons.find(b=>b.dataset.view==='top').click();
  assert.equal(result.calls.at(-1)[0],'flyTo');
  assert.equal(result.calls.at(-1)[1].orientation.pitch,-Math.PI/2);
});

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { build } from 'esbuild';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

test('maintenance does not claim motor status or enable real motor testing', async () => {
  const dir = await mkdtemp('node_modules/.firescene-test-');
  try {
    const result = await build({entryPoints:['src/Maintenance.tsx'],bundle:true,write:false,platform:'node',format:'esm',external:['react','react/jsx-runtime']});
    const path=`${dir}/maintenance.mjs`; await writeFile(path,result.outputFiles[0].text);
    const {Maintenance,sameSession,currentVehicleField,activeOutputFields,sensorState}=await import(pathToFileURL(`${process.cwd()}/${path}`));
    const connection={phase:'DISCONNECTED',source:'OFFLINE',port:null,error:null,last_heartbeat_ms:null,vehicle:null};
    const html=renderToStaticMarkup(React.createElement(Maintenance,{connection}));
    for (const text of ['OFFLINE','모터별 진단','상태 확인 불가','실제 모터 시험 잠김']) {
      assert.ok(html.includes(text),text);
    }
    assert.match(html,/<button[^>]*disabled[^>]*>실제 모터 시험 잠김<\/button>/);
    assert.ok(html.includes('실제 시험 결과가 아닙니다'));
    const live={...connection,phase:'CONNECTED',session_id:9};
    assert.equal(sameSession(live,9),true);
    assert.equal(sameSession(live,8),false);
    assert.equal(sameSession({...live,session_id:undefined},9),false);
    assert.equal(sameSession({...live,phase:'CONNECTION_LOST'},9),false);
    const vehicle={...live,vehicle:{system_id:42,component_id:1}};
    const field={status:'LIVE',value:0,text:null,system_id:42,component_id:1,timestamp_ms:10000};
    assert.equal(currentVehicleField(field,vehicle,12000,2000),true);
    assert.equal(currentVehicleField(field,vehicle,12001,2000),false);
    assert.equal(currentVehicleField(field,vehicle,9999,2000),false);
    assert.equal(currentVehicleField({...field,system_id:43},vehicle,10000,2000),false);
    assert.equal(currentVehicleField({...field,component_id:2},vehicle,10000,2000),false);
    assert.equal(currentVehicleField({...field,status:'STALE'},vehicle,10000,2000),false);
    assert.deepEqual(activeOutputFields({servo_output_0_1:field},vehicle,10000),[{label:'포트 0 채널 1',value:0,timestamp:10000}]);
    assert.deepEqual(activeOutputFields({servo_output_0_1:field},vehicle,12001),[]);
    const sensors=Object.fromEntries(['sensors_present','sensors_enabled','sensors_health'].map(k=>[k,{...field,value:3}]));
    assert.match(sensorState(sensors,vehicle,9,10000,1),/정상 보고/);
    assert.equal(sensorState(sensors,vehicle,8,10000,1),'확인 불가');
    assert.equal(sensorState(sensors,vehicle,9,20001,1),'미수신 또는 오래됨');
    assert.equal(sensorState({...sensors,sensors_health:{...sensors.sensors_health,value:2}},vehicle,9,10000,1),'이상 보고');
    assert.equal(sensorState(sensors,vehicle,9,10000,4),'보고되지 않음');

  } finally { await rm(dir,{recursive:true,force:true}); }
});

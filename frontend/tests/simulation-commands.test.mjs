import {test} from 'node:test';
import assert from 'node:assert/strict';
import {build} from 'esbuild';
import {mkdtemp,writeFile,rm} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import React from 'react';
import {renderToStaticMarkup} from 'react-dom/server';

test('virtual commands remain locked without authority and distinguish acknowledgement from outcome',async()=>{
 const dir=await mkdtemp('node_modules/.firescene-command-test-');
 try {
  const result=await build({entryPoints:['src/SimulationCommands.tsx'],bundle:true,write:false,platform:'node',format:'esm',external:['react','react/jsx-runtime']});
  const path=`${dir}/commands.mjs`;await writeFile(path,result.outputFiles[0].text);
  const {SimulationCommands}=await import(pathToFileURL(`${process.cwd()}/${path}`));
  const command={id:1,session:1,kind:'ARM',status:'ACKNOWLEDGED',reason:null,armed:false,mode:'Position',model_applied:false};
  const render=(authority,cmd=command)=>renderToStaticMarkup(React.createElement(SimulationCommands,{ticket:1,authority,command:cmd,onRequest:()=>{}}));
  assert.match(render('CONTROL LOCKED'),/앱을 종료하거나 재시작하면 사라집니다/);
  assert.match(render('CONTROL LOCKED'),/이전 앱 실행의 연결 세션 및 모의 기록은 복구되지 않습니다/);
  assert.match(render('CONTROL LOCKED'),/종료 시 진행 중이던 요청은 결과 확인 불가/);
  const locked=render('CONTROL LOCKED');assert.match(locked,/권한: CONTROL_LOCKED/);assert.match(locked,/<button[^>]*disabled[^>]*>ARM<\/button>/);
  const ack=render('SIMULATION CONTROL');assert.match(ack,/모의 승인 · 상태 확인 대기/);assert.doesNotMatch(ack,/모의 상태 확인 완료/);
  const uncertain=render('SIMULATION CONTROL',{...command,status:'TIMEOUT',model_applied:true});assert.match(uncertain,/결과 확인 불가/);
  const done=render('SIMULATION CONTROL',{...command,status:'COMPLETED',model_applied:true});assert.match(done,/모의 상태 확인 완료/);
 } finally {await rm(dir,{recursive:true,force:true});}
});
